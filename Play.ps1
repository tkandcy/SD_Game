$ErrorActionPreference = 'Stop'
$rustup = Join-Path $HOME '.cargo/bin/rustup.exe'
$cargo = Join-Path $HOME '.cargo/bin/cargo.exe'
$toolchain = 'stable-x86_64-pc-windows-gnu'
$compiler = & $rustup which --toolchain $toolchain rustc
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$toolchainRoot = Split-Path (Split-Path $compiler -Parent) -Parent
$tools = Join-Path $toolchainRoot 'lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained'
$packages = Join-Path $env:LOCALAPPDATA 'Microsoft/WinGet/Packages'
$assembler = Get-ChildItem $packages -Directory -Filter 'BrechtSanders.WinLibs*' -ErrorAction SilentlyContinue |
    Get-ChildItem -Recurse -Filter 'as.exe' | Select-Object -First 1
if ($assembler) { $env:Path = "$($assembler.DirectoryName);$env:Path" }
$localTools = Join-Path $PSScriptRoot 'target/toolchain-bin'
$env:Path = "$localTools;$tools;$env:Path"
if (!$env:WGPU_BACKEND) { $env:WGPU_BACKEND = 'dx12' }
Push-Location $PSScriptRoot
try {
    & $cargo "+$toolchain" run
    exit $LASTEXITCODE
} finally {
    Pop-Location
}



