param(
    [Parameter(Mandatory = $true)]
    [string] $Package
)

$ErrorActionPreference = "Stop"
$packagePath = [IO.Path]::GetFullPath($Package)
function Get-PackageFile([string] $RelativePath, [string] $Label) {
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or $RelativePath.Contains('\') -or
        $RelativePath.Contains(':') -or ($RelativePath.Split('/') | Where-Object { $_ -in @('', '.', '..') }) -or
        [IO.Path]::IsPathRooted($RelativePath)) {
        throw "invalid package path for ${Label}: $RelativePath"
    }
    $fullPath = [IO.Path]::GetFullPath((Join-Path $packagePath ($RelativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))))
    $root = $packagePath.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $comparison = if ($IsWindows) { [StringComparison]::OrdinalIgnoreCase } else { [StringComparison]::Ordinal }
    if (-not $fullPath.StartsWith($root, $comparison)) {
        throw "package path escapes the package directory: $RelativePath"
    }
    # A lexical path check cannot detect a symbolic link or Windows
    # junction that redirects the manifest or artifact outside the package.
    $current = $packagePath
    foreach ($segment in $RelativePath.Split('/')) {
        $current = Join-Path $current $segment
        $item = Get-Item -LiteralPath $current -Force -ErrorAction SilentlyContinue
        if ($null -eq $item) { throw "required package file is missing: $RelativePath" }
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "linked package path is not allowed: $RelativePath"
        }
    }
    if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) {
        throw "required package file is missing: $RelativePath"
    }
    return $fullPath
}

$packageItem = Get-Item -LiteralPath $packagePath -Force
if (-not $packageItem.PSIsContainer -or ($packageItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw "linked package path or non-directory package: $packagePath"
}
$manifestPath = Get-PackageFile 'widget.toml' 'widget.toml'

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
# Both release-manifest and registry generation hash these exact paths.
if ((& $value 'previewLight') -cne 'previews/light.webp' -or (& $value 'previewDark') -cne 'previews/dark.webp') {
    throw "release preview path must be previews/light.webp and previews/dark.webp"
}
$lightPath = Get-PackageFile 'previews/light.webp' 'previewLight'
$darkPath = Get-PackageFile 'previews/dark.webp' 'previewDark'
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
if ($entry -cnotin $widgetNames) {
    throw "entry must identify a declared widget: $entry"
}
if ($viewFormat -cnotin @('jsonc', 'toml')) {
    throw "unsupported viewFormat: $viewFormat"
}
foreach ($widgetName in $widgetNames) {
    Get-PackageFile "views/$widgetName.$viewFormat" "view for $widgetName" | Out-Null
}
$extensionPath = Get-PackageFile 'extension.toml' 'extension.toml'
$extensionManifest = Get-Content -Raw -LiteralPath $extensionPath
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
