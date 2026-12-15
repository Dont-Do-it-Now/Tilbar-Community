param(
    [Parameter(Mandatory = $true)]
    [string] $Package
)

$ErrorActionPreference = "Stop"
$packagePath = [IO.Path]::GetFullPath($Package)
$manifestPath = Join-Path $packagePath "widget.toml"

if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "widget.toml is missing: $manifestPath"
}

$manifest = Get-Content -Raw -LiteralPath $manifestPath
foreach ($required in @('id =', 'version =', 'type =', 'sdkRange =', 'license =', 'category =', 'entry =', 'runtime = "wasm"', 'viewFormat =')) {
    if ($manifest -notmatch [regex]::Escape($required)) {
        throw "required manifest field is missing: $required"
    }
}

$value = {
    param([string] $Name)
    $pattern = '(?m)^\s*' + [regex]::Escape($Name) + '\s*=\s*"([^"]+)"'
    [regex]::Match($manifest, $pattern).Groups[1].Value
}

$id = & $value 'id'
if ([string]::IsNullOrWhiteSpace($id)) {
    throw "id must contain only lowercase letters, digits, and hyphens"
}
if ($id -ne (Split-Path -Leaf $packagePath)) {
    throw "manifest id does not match package directory: $id"
}

function Get-PackageFile([string] $RelativePath, [string] $Label) {
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or $RelativePath.Contains('\') -or
        $RelativePath.Split('/') -contains '..' -or [IO.Path]::IsPathRooted($RelativePath)) {
        throw "invalid package path for ${Label}: $RelativePath"
    }
    $fullPath = [IO.Path]::GetFullPath((Join-Path $packagePath ($RelativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))))
    $root = $packagePath.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $fullPath.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) {
        throw "package path escapes the package directory: $RelativePath"
    }
    if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) {
        throw "required package file is missing: $RelativePath"
    }
    return $fullPath
}

$wasmPath = Get-PackageFile 'extension.wasm' 'extension.wasm'
$lightPath = Get-PackageFile (& $value 'previewLight') 'previewLight'
$darkPath = Get-PackageFile (& $value 'previewDark') 'previewDark'
$entry = & $value 'entry'
$viewFormat = & $value 'viewFormat'
if ($viewFormat -eq 'jsonc') {
    $widgetNames = [regex]::Matches($manifest, '(?s)\[\[widget\]\].*?(?=\r?\n\[\[|\z)') | ForEach-Object {
        [regex]::Match($_.Value, '(?m)^\s*name\s*=\s*"([a-z0-9-]+)"').Groups[1].Value
    }
    if ($widgetNames.Count -eq 0) {
        throw "widget.toml must declare at least one widget"
    }
    foreach ($widgetName in $widgetNames) {
        Get-PackageFile "views/$widgetName.jsonc" "view for $widgetName" | Out-Null
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $packagePath 'extension.toml') -PathType Leaf)) {
    throw "extension.toml is missing: $packagePath"
}
$extensionManifest = Get-Content -Raw -LiteralPath (Join-Path $packagePath 'extension.toml')
$extensionId = [regex]::Match($extensionManifest, '(?m)^\s*id\s*=\s*"([a-z0-9-]+)"').Groups[1].Value
if ($extensionId -ne $id) {
    throw "extension.toml id does not match widget.toml: $extensionId"
}
$magick = (Get-Command magick -ErrorAction SilentlyContinue).Source
if ([string]::IsNullOrWhiteSpace($magick)) {
    throw "ImageMagick `magick` command is required to verify preview dimensions"
}
foreach ($preview in @($lightPath, $darkPath)) {
    $geometry = (& $magick identify -format "%wx%h" $preview).Trim()
    if ($geometry -ne '803x154') {
        throw "preview must be 803x154: $preview is $geometry"
    }
}

Write-Output "manifest fields and package paths are valid: $id"
foreach ($file in @($wasmPath, $lightPath, $darkPath)) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant()
    Write-Output "$([IO.Path]::GetFileName($file)): $hash"
}
