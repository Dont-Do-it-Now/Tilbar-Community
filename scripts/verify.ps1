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
if ($id -cnotmatch '^[a-z0-9-]+$') {
    throw "id must contain only lowercase letters, digits, and hyphens"
}
if ($id -cne (Split-Path -Leaf $packagePath)) {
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
# Check only the core Wasm v1 preamble, not full validation or execution.
# Read eight bytes rather than loading an arbitrarily large package.
$wasmStream = [IO.File]::OpenRead($wasmPath)
try {
    $reader = [IO.BinaryReader]::new($wasmStream)
    $header = $reader.ReadBytes(8)
    if ([Convert]::ToHexString($header) -cne '0061736D01000000') {
        throw "WebAssembly v1 preamble is missing or unsupported: $wasmPath"
    }
} finally {
    $wasmStream.Dispose()
}
$lightPath = Get-PackageFile (& $value 'previewLight') 'previewLight'
$darkPath = Get-PackageFile (& $value 'previewDark') 'previewDark'
$entry = & $value 'entry'
$viewFormat = & $value 'viewFormat'
function Get-WidgetNames([string] $Text, [string] $Label) {
    $names = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $blocks = [regex]::Matches($Text, '(?ms)^[ \t]*\[\[widget\]\][ \t]*(?:#[^\r\n]*)?\r?\n(.*?)(?=^[ \t]*\[|\z)')
    foreach ($block in $blocks) {
        $name = [regex]::Match($block.Groups[1].Value, '(?m)^[ \t]*name[ \t]*=[ \t]*"([a-z0-9-]+)"[ \t]*(?:#[^\r\n]*)?\r?$').Groups[1].Value
        if (-not $name) { throw "invalid widget name in $Label" }
        if (-not $names.Add($name)) { throw "duplicate widget declaration in ${Label}: $name" }
    }
    if ($names.Count -eq 0) { throw "$Label must declare at least one widget" }
    return $names
}

$widgetNames = @(Get-WidgetNames $manifest 'widget.toml')
if ($viewFormat -eq 'jsonc') {
    foreach ($widgetName in $widgetNames) {
        Get-PackageFile "views/$widgetName.jsonc" "view for $widgetName" | Out-Null
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $packagePath 'extension.toml') -PathType Leaf)) {
    throw "extension.toml is missing: $packagePath"
}
$extensionManifest = Get-Content -Raw -LiteralPath (Join-Path $packagePath 'extension.toml')
$extensionId = [regex]::Match($extensionManifest, '(?m)^\s*id\s*=\s*"([a-z0-9-]+)"').Groups[1].Value
if ($extensionId -cne $id) {
    throw "extension.toml id does not match widget.toml: $extensionId"
}
$extensionNames = @(Get-WidgetNames $extensionManifest 'extension.toml')
if (Compare-Object -ReferenceObject $widgetNames -DifferenceObject $extensionNames -CaseSensitive) {
    throw "widget declarations differ between widget.toml and extension.toml"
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
