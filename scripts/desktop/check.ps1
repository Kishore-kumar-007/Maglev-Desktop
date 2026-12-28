$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Run on native Windows' }
Push-Location "$PSScriptRoot/../.."
try {
    [Environment]::OSVersion.VersionString
    $info = rustc -Vv
    $info
    if ($LASTEXITCODE -ne 0 -or !($info -match '^host: .*windows-')) { throw 'Need Windows Rust host' }
    cargo -V
    if ($LASTEXITCODE -ne 0) { throw 'Cargo unavailable' }
    $result = 0
    foreach ($action in 'check','test') {
        cargo $action --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features
        $status = $LASTEXITCODE
        Write-Output "cargo $action exit $status"
        if ($status) { $result = $status }
    }
    cargo test --locked -j 2 --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib
    $status = $LASTEXITCODE
    Write-Output "cargo test desktop-cli lib exit $status"
    if ($status) { $result = $status }
} finally {
    Pop-Location
}
exit $result
