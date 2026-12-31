param(
    [switch]$SelfCheckOnly,
    [ValidateRange(1,10)][int]$Mode = 1
)
$ErrorActionPreference = 'Stop'

function Find-Python {
    $candidates = @(
        @{ path = (Join-Path $PSScriptRoot 'python\python.exe'); flags = @() },
        @{ path = 'py.exe'; flags = @('-3') },
        @{ path = 'python.exe'; flags = @() }
    )
    foreach ($c in $candidates) {
        $cmd = Get-Command -Name $c.path -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$cmd -or $cmd.Source -match '\\WindowsApps\\python.exe$') { continue }
        $flags = @($c.flags)
        try {
            $v = & $cmd.Source @flags -I -c 'import sys,http.server,hashlib,threading,zipfile,json;assert sys.version_info >= (3,10);print(sys.version.split()[0])' 2>$null
            if ($LASTEXITCODE -eq 0 -and $v -match '^3\.\d+\.\d+$') {
                return @{ exe = $cmd.Source; flags = $flags; version = $v }
            }
        } catch { continue }
    }
    throw 'Python 3.10+ missing. Re-extract the complete R2B ZIP (including python\) or install x64 Python from python.org.'
}

function Valid-Runtime($pv) {
    return ($pv -match '^\d+\.\d+\.\d+\.\d+$' -and [version]$pv -ge [version]'1.0.1210.39')
}

function Verify-Package {
    $manifestPath = Join-Path $PSScriptRoot 'SHA256SUMS'
    if (!(Test-Path -LiteralPath $manifestPath)) { throw 'Missing SHA256SUMS manifest.' }
    $seen = @{}
    foreach ($line in (Get-Content -LiteralPath $manifestPath)) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        if ($line -notmatch '^([a-f0-9]{64}) [ *]([A-Za-z0-9_.\-/ ]+)$') { throw "Invalid checksum line: $line" }
        $file = $Matches[2]
        $hash = $Matches[1]
        if ($file.Contains('..') -or $file.StartsWith('/') -or $file.Contains('\') -or $seen[$file]) {
            throw "Unsafe manifest path: $file"
        }
        $seen[$file] = $true
        $full = Join-Path $PSScriptRoot ($file -replace '/', [IO.Path]::DirectorySeparatorChar)
        if (!(Test-Path -LiteralPath $full -PathType Leaf)) { throw "Missing package file: $file" }
        if ((Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) {
            throw "Checksum mismatch for $file. Re-extract a fresh ZIP."
        }
    }
    $required = @(
        'maglev-desktop-windows-x86_64.exe',
        'maglev-desktop-windows-x86_64-webview2-exp.exe',
        'maglev-windows-x86_64.exe',
        'startup.py',
        'torrent.py',
        'fixture.py',
        'qa-runner.py',
        'verify-windows-webview2.py',
        'run-qa.ps1',
        'WINDOWS-CHECKLIST.md'
    )
    foreach ($name in $required) {
        if (!$seen[$name]) { throw "Incomplete manifest; missing $name" }
    }
    foreach ($exe in (Get-ChildItem -LiteralPath $PSScriptRoot -File -Filter '*.exe')) {
        if (!$seen[$exe.Name]) { throw "Unexpected executable present: $($exe.Name)" }
    }
}

$resultsRoot = Join-Path $PSScriptRoot 'Results'
if (!(Test-Path -LiteralPath $resultsRoot)) {
    [IO.Directory]::CreateDirectory($resultsRoot) | Out-Null
}

if ($Mode -eq 10) {
    $zip = Join-Path $PSScriptRoot ('R2B-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.zip')
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
    $allow = '^(environment\.txt|test-log\.txt|webview2-report\.json|startup\.jsonl|wv2-\d+\.jsonl|bandwidth-report\.json|archive-report\.json|http-report\.json|manual-notes\.txt|manual-checklist\.md)$'
    try {
        foreach ($d in Get-ChildItem -LiteralPath $resultsRoot -Directory) {
            if ($d.Name -notmatch '^\d{8}-\d{6}-\d{3}(-mode\d+)?$' -or ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
            foreach ($f in Get-ChildItem -LiteralPath $d.FullName -File) {
                if ($f.Name -notmatch $allow -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
                [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, ($d.Name + '/' + $f.Name)) | Out-Null
            }
        }
    } finally {
        $archive.Dispose()
    }
    Write-Host "Exported $([IO.Path]::GetFileName($zip)). Review contents before sharing."
    exit 0
}

$runDir = Join-Path $resultsRoot ((Get-Date -Format 'yyyyMMdd-HHmmss-fff') + "-mode$Mode")
[IO.Directory]::CreateDirectory($runDir) | Out-Null
$log = Join-Path $runDir 'test-log.txt'
$envFile = Join-Path $runDir 'environment.txt'
$report = Join-Path $runDir 'webview2-report.json'
function Note($msg) { Write-Host $msg; Add-Content -LiteralPath $log -Value $msg -Encoding UTF8 }

$step = 'integrity'
try {
    Set-Content -LiteralPath $report -Value '{"status":"preflight incomplete"}' -Encoding ASCII
    Set-Content -LiteralPath $envFile -Value "OS=$([Environment]::OSVersion.Version) architecture=$env:PROCESSOR_ARCHITECTURE PowerShell=$($PSVersionTable.PSVersion)" -Encoding ASCII
    Note "Results/$([IO.Path]::GetFileName($runDir))"
    Verify-Package
    Note 'SHA256SUMS OK'

    $buildMeta = Join-Path $PSScriptRoot 'metadata\webview2\build.txt'
    if (Test-Path -LiteralPath $buildMeta) {
        $commit = Get-Content -LiteralPath $buildMeta | Select-String '^commit='
        Add-Content -LiteralPath $envFile -Value "Mode=$Mode $commit" -Encoding ASCII
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'WINDOWS-CHECKLIST.md') -Destination (Join-Path $runDir 'manual-checklist.md')

    $step = 'Windows x64 and standard account'
    if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        throw 'Use Windows x64 and 64-bit PowerShell.'
    }
    $principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
    if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Run under a standard (non-Administrator) account.'
    }
    if (Get-Process -Name 'maglev-desktop*' -ErrorAction SilentlyContinue) {
        throw 'Close running Maglev Desktop windows before testing.'
    }

    $step = 'WebView2 Evergreen Runtime'
    $wvId = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $version = $null
    foreach ($key in @("HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$wvId", "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$wvId")) {
        $pv = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).pv
        if (Valid-Runtime $pv) { $version = $pv; break }
    }
    if ($Mode -in @(1, 2, 3) -and !$version) {
        throw 'Microsoft Edge WebView2 Evergreen Runtime is missing or outdated. Install from Microsoft and re-run.'
    }
    if (Get-ChildItem Env:WEBVIEW2_* -ErrorAction SilentlyContinue) {
        throw 'WEBVIEW2_* environment overrides detected. Use a clean shell session.'
    }

    $step = 'Python'
    $py = Find-Python
    $flags = @($py.flags)
    Note "WebView2=$version Python=$($py.version)"
    Add-Content -LiteralPath $envFile -Value "WebView2=$version Python=$($py.version)" -Encoding ASCII

    $step = 'self-test'
    & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'verify-windows-webview2.py') --self-test
    if ($LASTEXITCODE) { throw 'WebView2 fixture self-test failed.' }
    & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'qa-runner.py') --self-test
    if ($LASTEXITCODE) { throw 'QA fixture self-test failed.' }

    if ($SelfCheckOnly -or $Mode -eq 1) {
        Set-Content -LiteralPath $report -Value '{"status":"preflight passed only"}' -Encoding ASCII
        Note 'Preflight passed.'
        exit 0
    }

    $config = [Environment]::GetFolderPath('ApplicationData')
    if (!$config) { throw 'Cannot locate Roaming AppData.' }
    if ($Mode -in @(2, 3, 4) -and (Test-Path -LiteralPath (Join-Path $config 'org.maglev.desktop\sites.json'))) {
        throw 'Existing org.maglev.desktop\sites.json detected. Use a fresh standard test account so personal data stays untouched.'
    }
    if ($env:MAGLEV_WV2_SELFTEST_PORT) { throw 'Remove MAGLEV_WV2_SELFTEST_PORT before running tests.' }

    if ($Mode -eq 2) {
        $step = 'startup probe'
        Note 'Automatic loopback startup probe. Do not interact for up to 95 seconds.'
        & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'startup.py') $runDir
        $rc = $LASTEXITCODE
        Note "Startup probe exit $rc"
        exit $rc
    }
    if ($Mode -in @(3, 4)) {
        $step = "WebView2 mode $Mode"
        & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'verify-windows-webview2.py') --results $runDir --config-dir $config --mode $Mode
        exit $LASTEXITCODE
    }
    if ($Mode -eq 6) {
        $step = 'torrent restart and scalability'
        $largeFixture = Join-Path $PSScriptRoot 'fixtures\large-513.torrent'
        Note "Offline 513-file TreeView preview fixture: $largeFixture"
        Note 'After the loopback torrent restart check finishes, preview large-513.torrent offline via Torrents -> Add -> Choose .torrent.'
        & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'verify-windows-webview2.py') --results $runDir --config-dir $config --mode 6
        exit $LASTEXITCODE
    }
    if ($Mode -in @(5, 7, 8, 9)) {
        $step = "QA mode $Mode"
        & $py.exe @flags -I -u (Join-Path $PSScriptRoot 'qa-runner.py') --mode $Mode --results $runDir --kit-dir $PSScriptRoot
        exit $LASTEXITCODE
    }
} catch {
    Note "Stopped during $step. See READ-ME-FIRST.txt."
    Write-Host $_.Exception.Message
    exit 1
}
