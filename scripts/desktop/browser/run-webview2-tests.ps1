# Physical Windows 10/11 test launcher (no Rust/Node/VS toolchain required).
# Run UNELEVATED from the extracted windows-webview2-test folder:
#   powershell -ExecutionPolicy Bypass -File .\run-webview2-tests.ps1
param(
    [switch]$SelfCheckOnly
)
$ErrorActionPreference = "Stop"

# Refuse Administrator runs so isolation reflects normal user privileges.
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Do not run as Administrator. Open a normal unelevated PowerShell window."
}

$exe = Join-Path $PSScriptRoot "maglev-desktop-windows-x86_64-webview2-exp.exe"
$normalExe = Join-Path $PSScriptRoot "maglev-desktop-windows-x86_64.exe"
$sums = Join-Path $PSScriptRoot "SHA256SUMS"
$harness = Join-Path $PSScriptRoot "verify-windows-webview2.py"
if (-not (Test-Path $exe)) { throw "Missing experimental executable: $exe" }
if (-not (Test-Path $harness)) { throw "Missing harness: $harness" }

# 1. Verify SHA-256 of every listed artifact.
if (Test-Path $sums) {
    Get-Content $sums | ForEach-Object {
        if ($_ -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            $want = $matches[1].ToLower()
            $file = Join-Path $PSScriptRoot $matches[2].Trim()
            if (-not (Test-Path $file)) { throw "Missing file from SHA256SUMS: $file" }
            $got = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
            if ($want -ne $got) { throw "SHA-256 mismatch for $($matches[2]): expected $want, got $got" }
        }
    }
    Write-Host "SHA256SUMS OK"
}

# 2. Check Microsoft Edge WebView2 Evergreen Runtime (>= 1.0.1210.39).
$wv2Keys = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
)
$wv2Ver = $null
foreach ($k in $wv2Keys) {
    if (Test-Path $k) {
        $pv = (Get-ItemProperty $k -ErrorAction SilentlyContinue).pv
        if ($pv) { $wv2Ver = $pv; break }
    }
}
if (-not $wv2Ver) {
    throw "Microsoft Edge WebView2 Runtime (Evergreen) not found. Install from Microsoft before testing."
}
Write-Host "WebView2 Evergreen version: $wv2Ver"

# 3. Locate Python 3 (needed only for the loopback fixture and verifier).
$py = $null
if (Get-Command py -ErrorAction SilentlyContinue) { $py = @("py", "-3") }
elseif (Get-Command python -ErrorAction SilentlyContinue) { $py = @("python") }
else {
    throw "Python 3 is required for fixture.py / verify-windows-webview2.py (install from python.org or Microsoft Store)."
}

if ($SelfCheckOnly) {
    & $py[0] @($py[1..($py.Length-1)]) $harness --downloads $env:TEMP --self-test
    exit $LASTEXITCODE
}

# 4. Prepare isolated disposable directories (existing app data and Downloads untouched).
$root = Join-Path $env:TEMP ("maglev-win-qa-" + [guid]::NewGuid().ToString("N"))
$state = Join-Path $root "state"
$dl = Join-Path $root "downloads"
$cfg = Join-Path $root "config"
$local = Join-Path $root "local"
New-Item -ItemType Directory -Force -Path $state, $dl, $cfg, $local | Out-Null

$oldState = $env:MAGLEV_STATE_DIR
$oldAppData = $env:APPDATA
$oldLocal = $env:LOCALAPPDATA
try {
    $env:MAGLEV_STATE_DIR = $state
    $env:APPDATA = $cfg
    $env:LOCALAPPDATA = $local
    Write-Host ""
    Write-Host "Disposable QA root: $root"
    Write-Host "Default-safe build (Browser disabled): $normalExe"
    Write-Host "Experimental WebView2 build: $exe"
    Write-Host ""
    Write-Host "Starting experimental build with disposable isolated state..."
    Start-Process -FilePath $exe
    $report = Join-Path $PSScriptRoot "webview2-report.json"
    & $py[0] @($py[1..($py.Length-1)]) $harness --downloads $dl --config-dir $cfg --expect-blocking --check-udf-cleanup --report $report
    $code = $LASTEXITCODE
    Write-Host "Manual checklist: $(Join-Path $PSScriptRoot 'WINDOWS-CHECKLIST.md')"
    exit $code
} finally {
    $env:MAGLEV_STATE_DIR = $oldState
    $env:APPDATA = $oldAppData
    $env:LOCALAPPDATA = $oldLocal
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
