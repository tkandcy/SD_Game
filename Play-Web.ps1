param([switch]$Lan)

$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot '.tools/trunk.exe'
if (!(Test-Path $bin)) { $bin = Join-Path $PSScriptRoot 'target/web-tools/trunk.exe' }
if (!(Test-Path $bin)) {
    $bin = (Get-Command trunk -CommandType Application).Source
}
$env:Path = "$PSScriptRoot/target/toolchain-bin;$HOME/.cargo/bin;$env:Path"
Push-Location $PSScriptRoot
try {
    $listenAddress = if ($Lan) { '0.0.0.0' } else { '127.0.0.1' }
    & $bin serve --address $listenAddress
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
