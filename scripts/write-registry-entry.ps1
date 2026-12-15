param(
    [Parameter(Mandatory = $true)]
    [string] $Package,
    [Parameter(Mandatory = $true)]
    [string] $BaseUrl,
    [string] $Output = "registry/${Package}-entry.toml"
)

$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$packagePath = [IO.Path]::GetFullPath((Join-Path $root "widgets/$Package"))
$manifestPath = Join-Path $packagePath "widget.toml"
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "widget.toml is missing: $manifestPath"
}

$manifest = Get-Content -Raw -LiteralPath $manifestPath
$field = {
    param([string] $Name)
    $pattern = '(?m)^\s*' + [regex]::Escape($Name) + '\s*=\s*"([^"]+)"'
    [regex]::Match($manifest, $pattern).Groups[1].Value
}
$id = & $field 'id'
$version = & $field 'version'
$category = & $field 'category'
if ([string]::IsNullOrWhiteSpace($id) -or [string]::IsNullOrWhiteSpace($version)) {
    throw "widget.toml has no id/version: $manifestPath"
}

$widgetBlocks = [regex]::Matches($manifest, '(?s)\[\[widget\]\].*?(?=\r?\n\[\[|\z)')
$widgets = foreach ($widgetBlock in $widgetBlocks) {
    $block = $widgetBlock.Value
    $widgetId = [regex]::Match($block, '(?m)^\s*name\s*=\s*"([a-z0-9-]+)"').Groups[1].Value
    $widgetLabel = [regex]::Match($block, '(?m)^\s*label\s*=\s*\{\s*en\s*=\s*"([^"]+)"').Groups[1].Value
    $widgetDescription = [regex]::Match($block, '(?m)^\s*description\s*=\s*\{\s*en\s*=\s*"([^"]+)"').Groups[1].Value
    $widgetWidth = [regex]::Match($block, '(?m)^\s*width\s*=\s*([0-9.]+)').Groups[1].Value
    $widgetHeight = [regex]::Match($block, '(?m)^\s*height\s*=\s*([0-9.]+)').Groups[1].Value
    if ([string]::IsNullOrWhiteSpace($widgetId)) {
        throw "widget.toml has a widget without a valid name: $manifestPath"
    }
    if ([string]::IsNullOrWhiteSpace($widgetLabel)) { $widgetLabel = $widgetId }
    if ([string]::IsNullOrWhiteSpace($widgetWidth)) { $widgetWidth = '420' }
    if ([string]::IsNullOrWhiteSpace($widgetHeight)) { $widgetHeight = '154' }
    '{ id = "' + $widgetId + '", name = "' + $widgetLabel + '", description = "' + $widgetDescription + '", width = ' + $widgetWidth + ', height = ' + $widgetHeight + ' }'
}
if ($widgets.Count -eq 0) {
    throw "widget.toml has no widgets: $manifestPath"
}
$firstWidget = $widgetBlocks[0].Value
$label = [regex]::Match($firstWidget, '(?m)^\s*label\s*=\s*\{\s*en\s*=\s*"([^"]+)"').Groups[1].Value
$description = [regex]::Match($firstWidget, '(?m)^\s*description\s*=\s*\{\s*en\s*=\s*"([^"]+)"').Groups[1].Value
if ([string]::IsNullOrWhiteSpace($label)) { $label = $id }
$base = $BaseUrl.TrimEnd('/') + "/$id/$version"
$hash = {
    param([string] $RelativePath)
    $path = Join-Path $packagePath ($RelativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "release file is missing: $path"
    }
    (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLowerInvariant()
}

$lines = [System.Collections.Generic.List[string]]::new()
$lines.Add('[[extension]]')
$lines.Add('id = "' + $id + '"')
$lines.Add('name = "' + $label + '"')
$lines.Add('description = "' + $description + '"')
$lines.Add('version = "' + $version + '"')
$lines.Add('manifest = "' + $base + '/extension.toml"')
$lines.Add('manifest_sha256 = "' + (& $hash 'extension.toml') + '"')
$lines.Add('wasm = "' + $base + '/extension.wasm"')
$lines.Add('wasm_sha256 = "' + (& $hash 'extension.wasm') + '"')
$lines.Add('community_manifest = "' + $base + '/widget.toml"')
$lines.Add('community_manifest_sha256 = "' + (& $hash 'widget.toml') + '"')
$lines.Add('preview = "' + $base + '/previews/light.webp"')
$lines.Add('preview_sha256 = "' + (& $hash 'previews/light.webp') + '"')
$lines.Add('preview_light = "' + $base + '/previews/light.webp"')
$lines.Add('preview_light_sha256 = "' + (& $hash 'previews/light.webp') + '"')
$lines.Add('preview_dark = "' + $base + '/previews/dark.webp"')
$lines.Add('preview_dark_sha256 = "' + (& $hash 'previews/dark.webp') + '"')
$lines.Add('category = "' + $category + '"')
$lines.Add('widgets = [' + ($widgets -join ', ') + ']')

$outputPath = [IO.Path]::GetFullPath((Join-Path $root $Output))
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $outputPath) | Out-Null
Set-Content -LiteralPath $outputPath -Value $lines -Encoding utf8
Write-Host "생성됨: $outputPath"
