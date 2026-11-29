$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$iscc = Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"
$targetDir = Join-Path $root "target_win7_msvc"
$installer = Join-Path $root "installer\ResidentTyper-Win7.iss"

if (-not (Test-Path -LiteralPath $cargo)) {
    throw "Cargo was not found: $cargo"
}
if (-not (Test-Path -LiteralPath $iscc)) {
    throw "Inno Setup was not found: $iscc"
}

$previousRustFlags = $env:RUSTFLAGS
$previousRegistryProtocol = $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL
try {
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL = "sparse"
    & $cargo +1.77.2-x86_64-pc-windows-msvc build `
        --offline `
        --release `
        --target x86_64-pc-windows-msvc `
        --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) {
        throw "Windows 7 build failed with exit code $LASTEXITCODE"
    }
} finally {
    $env:RUSTFLAGS = $previousRustFlags
    $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL = $previousRegistryProtocol
}

& $iscc $installer
if ($LASTEXITCODE -ne 0) {
    throw "Installer build failed with exit code $LASTEXITCODE"
}

Write-Host "Build complete: release\ResidentTyper-v1.5.6-Windows7-x64-Setup.exe"
