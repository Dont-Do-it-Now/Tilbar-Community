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
# Registry metadata uses the template's single-line TOML fields. Restrict
# these checks to the root, rather than accepting comments or widget fields.
# This is a contract check, not a general-purpose TOML parser.
$rootManifest = [regex]::new('(?m)^[ \t]*\[').Split($manifest, 2)[0]
function Get-RootField([string] $Name) {
    $pattern = '(?m)^[ \t]*' + [regex]::Escape($Name) + '[ \t]*=[ \t]*([^\r\n]*)'
    $matches = [regex]::Matches($rootManifest, $pattern)
    if ($matches.Count -eq 0) { throw "required manifest field is missing: $Name" }
    if ($matches.Count -ne 1) { throw "duplicate manifest field: $Name" }
    return $matches[0].Groups[1].Value
}
$rootFields = @{}
foreach ($required in @('id', 'version', 'type', 'sdkRange', 'license', 'category', 'entry', 'runtime', 'viewFormat', 'previewLight', 'previewDark')) {
    $raw = Get-RootField $required
    $parsed = [regex]::Match($raw, '^"([^"\\\r\n]+)"[ \t]*(?:#.*)?$')
    if (-not $parsed.Success -or [string]::IsNullOrWhiteSpace($parsed.Groups[1].Value)) {
        throw "manifest field must be a nonempty plain quoted string: $required"
    }
    $rootFields[$required] = $parsed.Groups[1].Value
}
$value = { param([string] $Name) $rootFields[$Name] }
if ((& $value 'runtime') -cne 'wasm') { throw "runtime must be wasm" }
if ((& $value 'type') -cne 'widget') { throw "type must be widget" }
# Version becomes an immutable release URL segment. Accept semantic version
# core and optional prerelease/build identifiers, not arbitrary paths.
if ((& $value 'version') -cnotmatch '^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$') {
    throw "version must be a release-safe semantic version"
}
# Explicitly require even an empty permission list. Permission identifiers
# are not granted or executed by the verifier.
$permissions = Get-RootField 'permissions'
if ($permissions -notmatch '^\[[ \t]*(?:"[^"\\\r\n]+"[ \t]*(?:,[ \t]*"[^"\\\r\n]+"[ \t]*)*,?[ \t]*)?\][ \t]*(?:#.*)?$') {
    throw "permissions must be an array of plain quoted strings"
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
        $nameFields = [regex]::Matches($block.Groups[1].Value, '(?m)^[ \t]*name[ \t]*=[ \t]*([^\r\n]*)')
        if ($nameFields.Count -ne 1) { throw "invalid widget name in $Label (expected exactly one name field)" }
        $name = [regex]::Match($nameFields[0].Groups[1].Value, '^"([a-z0-9-]+)"[ \t]*(?:#[^\r\n]*)?$').Groups[1].Value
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
# JSONC views may contain comments and trailing commas. A parser, not
# comment-stripping regex, preserves quoted URLs and other literal syntax.
# This checks document syntax/root shape; the host still validates widget
# semantics, and TOML views retain their existing path-only check.
$jsonOptions = [System.Text.Json.JsonDocumentOptions]::new()
$jsonOptions.CommentHandling = [System.Text.Json.JsonCommentHandling]::Skip
$jsonOptions.AllowTrailingCommas = $true
foreach ($widgetName in $widgetNames) {
    $viewPath = Get-PackageFile "views/$widgetName.$viewFormat" "view for $widgetName"
    if ($viewFormat -ceq 'jsonc') {
        $document = $null
        try {
            $document = [System.Text.Json.JsonDocument]::Parse([IO.File]::ReadAllText($viewPath), $jsonOptions)
        } catch {
            throw "invalid JSONC view for ${widgetName}: $($_.Exception.Message)"
        }
        try {
            if ($document.RootElement.ValueKind -ne [System.Text.Json.JsonValueKind]::Object) {
                throw "JSONC view root must be an object: $widgetName"
            }
        } finally {
            $document.Dispose()
        }
    }
}
$extensionPath = Get-PackageFile 'extension.toml' 'extension.toml'
$extensionManifest = Get-Content -Raw -LiteralPath $extensionPath
# The loader's package ID belongs in the root table. A name inside a
# widget table or a duplicate root key cannot establish package identity.
$extensionRoot = [regex]::new('(?m)^[ \t]*\[').Split($extensionManifest, 2)[0]
$extensionIds = [regex]::Matches($extensionRoot, '(?m)^[ \t]*id[ \t]*=[ \t]*([^\r\n]*)')
if ($extensionIds.Count -ne 1) { throw "extension.toml must declare exactly one root id" }
$extensionIdMatch = [regex]::Match($extensionIds[0].Groups[1].Value, '^"([a-z0-9-]+)"[ \t]*(?:#[^\r\n]*)?$')
if (-not $extensionIdMatch.Success) { throw "extension.toml root id must be a plain quoted widget ID" }
$extensionId = $extensionIdMatch.Groups[1].Value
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
    # Validate the declared container before asking ImageMagick to decode it.
    # A file extension or matching dimensions alone do not make it a WebP.
    $stream = [IO.File]::OpenRead($preview)
    try {
        if ($stream.Length -lt 12) { throw "invalid WebP container: $preview" }
        $reader = [IO.BinaryReader]::new($stream)
        $riff = [Text.Encoding]::ASCII.GetString($reader.ReadBytes(4))
        $declaredSize = $reader.ReadUInt32()
        $format = [Text.Encoding]::ASCII.GetString($reader.ReadBytes(4))
        if ($riff -cne 'RIFF' -or $format -cne 'WEBP') {
            throw "invalid WebP container: $preview"
        }
        if ($stream.Length -ne ([long]$declaredSize + 8)) {
            throw "WebP container size does not match file length: $preview"
        }
    } finally {
        $stream.Dispose()
    }
    # Force the WebP decoder and require one frame with the gallery dimensions.
    $geometry = @(& $magick identify -format "%m %wx%h\n" "webp:$preview")
    if ($LASTEXITCODE -ne 0 -or $geometry.Count -ne 1 -or $geometry[0].Trim() -cne 'WEBP 803x154') {
        throw "preview must be a single 803x154 WebP image: $preview"
    }
}

Write-Output "manifest fields and package paths are valid: $id"
foreach ($file in @($wasmPath, $lightPath, $darkPath)) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant()
    Write-Output "$([IO.Path]::GetFileName($file)): $hash"
}
