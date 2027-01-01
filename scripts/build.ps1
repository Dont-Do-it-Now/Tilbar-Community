param(
    [string]$Package = "day-timeline"
)

$ErrorActionPreference = "Stop"
$packageDir = Join-Path $PSScriptRoot "..\widgets\$Package"
$manifest = Join-Path $packageDir "Cargo.toml"

if (-not (Test-Path -LiteralPath $manifest)) {
    throw "위젯 패키지를 찾을 수 없습니다: $Package"
}

cargo build --release --target wasm32-unknown-unknown --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed: $Package" }

$crateName = "tilbar-community-$Package".Replace('-', '_')
$workspaceDir = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$wasm = Join-Path $workspaceDir "target\wasm32-unknown-unknown\release\$crateName.wasm"
if (-not (Test-Path -LiteralPath $wasm)) {
    throw "WASM 산출물을 찾을 수 없습니다: $wasm"
}

Copy-Item -LiteralPath $wasm -Destination (Join-Path $packageDir "extension.wasm") -Force
Write-Host "생성됨: $packageDir\extension.wasm"
