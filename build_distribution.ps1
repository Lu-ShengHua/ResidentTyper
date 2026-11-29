$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$previousFlags = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    foreach ($variant in @('windows','Windows7')) {
        $isWin7 = $variant -eq 'Windows7'
        $toolchain = if ($isWin7) { '1.77.2-x86_64-pc-windows-msvc' } else { 'stable-x86_64-pc-windows-msvc' }
        $target = if ($isWin7) { 'target_win7_msvc' } else { 'target_v156_msvc' }
        $buildArgs = @("+$toolchain", 'build', '--offline', '--locked', '--release', '--target-dir', $target)
        if ($isWin7) { $buildArgs += @('--target','x86_64-pc-windows-msvc') }
        & cargo @buildArgs
        if ($LASTEXITCODE -ne 0) { throw "Build failed: $variant" }
        $exe = if ($isWin7) { "$target/x86_64-pc-windows-msvc/release/resident_typer_demo.exe" } else { "$target/release/resident_typer_demo.exe" }
        $package = "release/ResidentTyper-v1.5.6-$variant-x64"
        New-Item -ItemType Directory -Path $package -Force | Out-Null
        Copy-Item -LiteralPath $exe -Destination $package -Force
        Copy-Item -LiteralPath 可修改文本,scripts -Destination $package -Recurse -Force
        Copy-Item -LiteralPath README.md,版本更新记录.txt -Destination $package -Force
        Compress-Archive -Path "$package/*" -DestinationPath "$package.zip" -Force
        $iscc = Join-Path $env:LOCALAPPDATA 'Programs/Inno Setup 6/ISCC.exe'
        $installer = if ($isWin7) { 'installer/ResidentTyper-Win7.iss' } else { 'installer/ResidentTyper-Win10.iss' }
        & $iscc /Q $installer
        if ($LASTEXITCODE -ne 0) { throw "Installer failed: $variant" }
    }
    Copy-Item -LiteralPath target_v156_msvc/release/resident_typer_demo.exe -Destination resident_typer_demo.exe -Force
    Get-ChildItem release -Filter '*v1.5.6*.exe' | ForEach-Object {
        $checksum = (Get-FileHash -LiteralPath $_.FullName).Hash
        "$checksum  $($_.Name)" | Set-Content -LiteralPath ($_.FullName + '.sha256.txt') -Encoding ascii
    }
} finally {
    $env:RUSTFLAGS = $previousFlags
    Pop-Location
}
