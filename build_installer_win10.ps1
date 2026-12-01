$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$iscc = Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"
$installer = Join-Path $root "installer\ResidentTyper-Win10-11.iss"
$version = "1.5.6"
$output = Join-Path $root "release\ResidentTyper-v$version-Windows10-11-x64-Setup.exe"

if (-not (Test-Path -LiteralPath $cargo)) {
    throw "Cargo was not found: $cargo"
}
if (-not (Test-Path -LiteralPath $iscc)) {
    throw "Inno Setup was not found: $iscc"
}
if (-not (Test-Path -LiteralPath $installer)) {
    throw "Installer script was not found: $installer"
}

& $cargo +stable-x86_64-pc-windows-msvc build `
    --release `
    --offline `
    --manifest-path (Join-Path $root "Cargo.toml")
if ($LASTEXITCODE -ne 0) {
    throw "Release build failed with exit code $LASTEXITCODE"
}

& $iscc /Q $installer
if ($LASTEXITCODE -ne 0) {
    throw "Installer build failed with exit code $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $output)) {
    throw "Installer output was not created: $output"
}

$hash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash
"$hash  $(Split-Path -Leaf $output)" |
    Set-Content -LiteralPath ($output + ".sha256.txt") -Encoding ascii
Write-Host "Build complete: $output"
Write-Host "SHA256: $hash"
