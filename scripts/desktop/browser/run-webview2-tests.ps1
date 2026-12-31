param([switch]$SelfCheckOnly)
$ErrorActionPreference = 'Stop'
function Find-Python {
    foreach ($name in @((Join-Path $PSScriptRoot 'python/python.exe'),'py.exe','python.exe')) {
        $cmd = Get-Command -Name $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$cmd -or $cmd.Source -match '\\WindowsApps\\python.exe$') { continue }
        $flags = @()
        if ($name -eq 'py.exe') { $flags = @('-3') }
        try {
            $v = & $cmd.Source @flags -I -c 'import sys,http.server,hashlib,threading;assert sys.version_info >= (3,10);print(sys.version.split()[0])' 2>$null
            if ($LASTEXITCODE -eq 0 -and $v -match '^3\.\d+\.\d+$') {
                return @{exe=$cmd.Source; flags=$flags; version=$v}
            }
        } catch { continue }
    }
    throw 'Python 3.10+ missing. Re-extract the complete package including python or install x64 Python from python.org.'
}
function Valid-Runtime($pv) {
    return ($pv -match '^\d+\.\d+\.\d+\.\d+$' -and [version]$pv -ge [version]'1.0.1210.39')
}
function Verify-Package {
    $seen = @{}
    foreach ($line in (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'SHA256SUMS'))) {
        if ($line -notmatch '^([a-f0-9]{64}) [ *]([a-z0-9_.\-/]+)$') { throw 'Invalid checksum manifest.' }
        $file = $Matches[2]
        $hash = $Matches[1]
        if ($file.Contains('..') -or $file.StartsWith('/') -or $seen[$file]) { throw 'Unsafe manifest.' }
        $seen[$file]=$true
        if ((Get-FileHash -LiteralPath (Join-Path $PSScriptRoot $file) -Algorithm SHA256).Hash -ne $hash) { throw "Checksum mismatch for $file. Extract a fresh ZIP." }
    }
    foreach ($name in @('maglev-desktop-windows-x86_64.exe','maglev-desktop-windows-x86_64-webview2-exp.exe','fixture.py','verify-windows-webview2.py','run-webview2-tests.ps1','WINDOWS-CHECKLIST.md')) {
        if (!$seen[$name]) { throw 'Incomplete manifest.' }
    }
    foreach ($file in (Get-ChildItem -LiteralPath $PSScriptRoot -File -Filter '*.exe')) {
        if (!$seen[$file.Name]) { throw 'Unexpected executable.' }
    }
}
$results = Join-Path $PSScriptRoot ('Results/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[IO.Directory]::CreateDirectory($results) | Out-Null
$log = Join-Path $results 'test-log.txt'
$envFile = Join-Path $results 'environment.txt'
$report = Join-Path $results 'webview2-report.json'
function Note($msg) { Write-Host $msg; Add-Content -LiteralPath $log -Value $msg -Encoding UTF8 }
$step = 'integrity'
try {
    Set-Content -LiteralPath $report -Value '{"status":"preflight incomplete"}' -Encoding ASCII
    Set-Content -LiteralPath $envFile -Value "OS=$([Environment]::OSVersion.Version) architecture=$env:PROCESSOR_ARCHITECTURE PowerShell=$($PSVersionTable.PSVersion)" -Encoding ASCII
    Note "Results/$([IO.Path]::GetFileName($results))"
    Verify-Package
    Note 'SHA256SUMS OK'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'WINDOWS-CHECKLIST.md') -Destination (Join-Path $results 'manual-checklist.md')
    $step = 'Windows x64 and standard account'
    if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Use Windows x64 and 64-bit PowerShell.' }
    $principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
    if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run without Administrator privileges.' }
    if (Get-Process -Name 'maglev-desktop*' -ErrorAction SilentlyContinue) { throw 'Close Maglev Desktop first when safe.' }
    $step = 'Evergreen runtime'
    $id = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $version = $null
    foreach ($key in @("HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$id","HKCU:\Software\Microsoft\EdgeUpdate\Clients\$id")) {
        $pv = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).pv
        if (Valid-Runtime $pv) { $version=$pv; break }
    }
    if (!$version) { throw 'Install or update Microsoft Edge WebView2 Evergreen Runtime from Microsoft.' }
    if (Get-ChildItem Env:WEBVIEW2_* -ErrorAction SilentlyContinue) { throw 'Use a clean session without WEBVIEW2 overrides.' }
    $step = 'Python'
    $py = Find-Python
    $flags = @($py.flags)
    Note "WebView2 $version / Python $($py.version)"
    Add-Content -LiteralPath $envFile -Value "WebView2=$version Python=$($py.version)" -Encoding ASCII
    $step = 'fixture'
    $script = Join-Path $PSScriptRoot 'verify-windows-webview2.py'
    & $py.exe @flags -I -u $script --self-test
    if ($LASTEXITCODE) { throw 'Fixture self-test failed.' }
    if ($SelfCheckOnly) { exit 0 }
    $config = [Environment]::GetFolderPath('ApplicationData')
    if (!$config) { throw 'Cannot locate Roaming AppData.' }
    & $py.exe @flags -I -u $script --results $results --config-dir $config
    exit $LASTEXITCODE
} catch {
    Note "Stopped during $step. See READ-ME-FIRST.txt."
    Write-Host $_.Exception.Message
    exit 1
}
