param(
    [string] $Output = "registry/release-manifest.toml"
)

$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$outputPath = [IO.Path]::GetFullPath((Join-Path $root $Output))
$lines = [System.Collections.Generic.List[string]]::new()
$lines.Add("schema = 1")
$lines.Add("")

Get-ChildItem -LiteralPath (Join-Path $root "widgets") -Directory | Sort-Object Name | ForEach-Object {
    $packagePath = $_.FullName
    # Match registry generation: do not write integrity metadata for
    # unverified files, mismatched IDs, unsafe paths or corrupt artifacts.
    & (Join-Path $PSScriptRoot 'verify.ps1') -Package $packagePath | Out-Null
    $manifestPath = Join-Path $packagePath "widget.toml"
    $manifest = Get-Content -Raw -LiteralPath $manifestPath
    $rootManifest = [regex]::new('(?m)^[ \t]*\[').Split($manifest, 2)[0]
    $id = [regex]::Match($rootManifest, '(?m)^\s*id\s*=\s*"([a-z0-9-]+)"').Groups[1].Value
    $version = [regex]::Match($rootManifest, '(?m)^\s*version\s*=\s*"([^"]+)"').Groups[1].Value
    if ([string]::IsNullOrWhiteSpace($id) -or [string]::IsNullOrWhiteSpace($version)) {
        throw "widget.toml has no id/version: $manifestPath"
    }

    $lines.Add("[[package]]")
    $lines.Add('id = "' + $id + '"')
    $lines.Add('version = "' + $version + '"')
    $lines.Add('path = "widgets/' + $_.Name + '"')
    foreach ($file in @("widget.toml", "extension.toml", "extension.wasm", "previews/light.webp", "previews/dark.webp")) {
        $path = Join-Path $packagePath ($file.Replace('/', [IO.Path]::DirectorySeparatorChar))
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "release file is missing: $path"
        }
        $name = $file.Replace('/', '_').Replace('.', '_')
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLowerInvariant()
        $lines.Add($name + '_sha256 = "' + $hash + '"')
    }
    $lines.Add("")
}

$parent = Split-Path -Parent $outputPath
New-Item -ItemType Directory -Force -Path $parent | Out-Null
Set-Content -LiteralPath $outputPath -Value $lines -Encoding utf8
Write-Host "생성됨: $outputPath"
