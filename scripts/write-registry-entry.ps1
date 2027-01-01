param(
    [Parameter(Mandatory = $true)]
    [string] $Package,
    [Parameter(Mandatory = $true)]
    [string] $BaseUrl,
    [string] $Output = "registry/${Package}-entry.toml"
)

$ErrorActionPreference = "Stop"
if ($Package -cnotmatch '^[a-z0-9-]+$') { throw "Package must be a lowercase widget ID" }
$uri = $null
if ($BaseUrl -match '["\\\s\x00-\x1F\x7F]' -or -not [Uri]::TryCreate($BaseUrl, [UriKind]::Absolute, [ref]$uri) -or
    $uri.Scheme -ne 'https' -or [string]::IsNullOrWhiteSpace($uri.Host) -or
    $uri.UserInfo -or $uri.Query -or $uri.Fragment) {
    throw "An HTTPS base URL without credentials, query or fragment is required"
}
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$packagePath = [IO.Path]::GetFullPath((Join-Path $root "widgets/$Package"))
# Registry generation must not turn an unverified artifact into an installable
# gallery record. Validate the actual files that will be hashed below.
& (Join-Path $PSScriptRoot 'verify.ps1') -Package $packagePath | Out-Null
$manifestPath = Join-Path $packagePath "widget.toml"
$manifest = Get-Content -Raw -LiteralPath $manifestPath
$rootManifest = [regex]::new('(?m)^[ \t]*\[').Split($manifest, 2)[0]
$field = {
    param([string] $Name)
    $pattern = '(?m)^[ \t]*' + [regex]::Escape($Name) + '[ \t]*=[ \t]*"([^"\\\r\n]+)"'
    [regex]::Match($rootManifest, $pattern).Groups[1].Value
}
$id = & $field 'id'
$version = & $field 'version'
$category = & $field 'category'
$entry = & $field 'entry'

function Read-FieldLine([string] $Block, [string] $Name) {
    $pattern = '(?m)^[ \t]*' + [regex]::Escape($Name) + '[ \t]*=[ \t]*([^\r\n]*)'
    $matches = [regex]::Matches($Block, $pattern)
    if ($matches.Count -eq 0) { return $null }
    if ($matches.Count -ne 1) { throw "duplicate registry metadata field: $Name" }
    return $matches[0].Groups[1].Value.Trim()
}
function Read-LocalizedText([string] $Block, [string] $Name, [string] $Default) {
    $raw = Read-FieldLine $Block $Name
    if ($null -eq $raw) { return $Default }
    $map = [regex]::Match($raw, '^\{(.*?)\}[ \t]*(?:#.*)?$')
    if (-not $map.Success) { throw "invalid localized registry metadata: $Name" }
    $inner = $map.Groups[1].Value.Trim()
    if (-not $inner) { return $Default }
    $token = [regex]::new('\G[ \t]*([A-Za-z0-9_-]+)[ \t]*=[ \t]*("(?:[^"\\\r\n]|\\.)*")[ \t]*(,|$)')
    $values = [System.Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $offset = 0
    while ($offset -lt $inner.Length) {
        $match = $token.Match($inner, $offset)
        if (-not $match.Success -or $match.Index -ne $offset) { throw "invalid localized registry metadata: $Name" }
        $language = $match.Groups[1].Value
        if ($values.ContainsKey($language)) { throw "duplicate language in registry metadata: $Name" }
        try {
            $values[$language] = [string](ConvertFrom-Json -InputObject $match.Groups[2].Value -ErrorAction Stop)
        } catch { throw "unsupported quoted string in registry metadata: $Name" }
        $offset += $match.Length
        if ($match.Groups[3].Value -eq ',' -and $offset -eq $inner.Length) { throw "trailing comma in registry metadata: $Name" }
    }
    if ($values.ContainsKey('en') -and -not [string]::IsNullOrWhiteSpace($values['en'])) { return $values['en'] }
    return $Default
}
function Read-Dimension([string] $Block, [string] $Name, [string] $Default) {
    $raw = Read-FieldLine $Block $Name
    if ($null -eq $raw) { return $Default }
    $match = [regex]::Match($raw, '^((?:0|[1-9][0-9]*)(?:\.[0-9]+)?)[ \t]*(?:#.*)?$')
    [double] $number = 0
    if (-not $match.Success -or
        -not [double]::TryParse($match.Groups[1].Value, [Globalization.NumberStyles]::AllowDecimalPoint,
            [Globalization.CultureInfo]::InvariantCulture, [ref]$number) -or
        -not [double]::IsFinite($number) -or $number -le 0) {
        throw "registry $Name must be a positive finite decimal"
    }
    return $match.Groups[1].Value
}
function Quote-RegistryString([string] $Value) {
    # JSON-compatible quoted strings are also TOML basic strings.
    return ConvertTo-Json -InputObject $Value -Compress
}

$widgetBlocks = [regex]::Matches($manifest, '(?ms)^[ \t]*\[\[widget\]\][ \t]*(?:#[^\r\n]*)?\r?\n(.*?)(?=^[ \t]*\[|\z)')
$metadata = @(
    foreach ($widgetBlock in $widgetBlocks) {
        $block = $widgetBlock.Groups[1].Value
        $widgetId = [regex]::Match($block, '(?m)^[ \t]*name[ \t]*=[ \t]*"([a-z0-9-]+)"').Groups[1].Value
        [pscustomobject]@{
            Id = $widgetId
            Label = Read-LocalizedText $block 'label' $widgetId
            Description = Read-LocalizedText $block 'description' ''
            Width = Read-Dimension $block 'width' '420'
            Height = Read-Dimension $block 'height' '154'
        }
    }
)
$entryWidget = @($metadata | Where-Object { $_.Id -ceq $entry })
if ($entryWidget.Count -ne 1) { throw "cannot resolve registry entry widget" }
$widgets = foreach ($widget in $metadata) {
    '{ id = ' + (Quote-RegistryString $widget.Id) + ', name = ' + (Quote-RegistryString $widget.Label) +
        ', description = ' + (Quote-RegistryString $widget.Description) + ', width = ' + $widget.Width +
        ', height = ' + $widget.Height + ' }'
}
$base = $uri.AbsoluteUri.TrimEnd('/') + "/$id/$version"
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
$lines.Add('id = ' + (Quote-RegistryString $id))
$lines.Add('name = ' + (Quote-RegistryString $entryWidget[0].Label))
$lines.Add('description = ' + (Quote-RegistryString $entryWidget[0].Description))
$lines.Add('version = ' + (Quote-RegistryString $version))
$lines.Add('manifest = ' + (Quote-RegistryString ($base + '/extension.toml')))
$lines.Add('manifest_sha256 = "' + (& $hash 'extension.toml') + '"')
$lines.Add('wasm = ' + (Quote-RegistryString ($base + '/extension.wasm')))
$lines.Add('wasm_sha256 = "' + (& $hash 'extension.wasm') + '"')
$lines.Add('community_manifest = ' + (Quote-RegistryString ($base + '/widget.toml')))
$lines.Add('community_manifest_sha256 = "' + (& $hash 'widget.toml') + '"')
$lines.Add('preview = ' + (Quote-RegistryString ($base + '/previews/light.webp')))
$lines.Add('preview_sha256 = "' + (& $hash 'previews/light.webp') + '"')
$lines.Add('preview_light = ' + (Quote-RegistryString ($base + '/previews/light.webp')))
$lines.Add('preview_light_sha256 = "' + (& $hash 'previews/light.webp') + '"')
$lines.Add('preview_dark = ' + (Quote-RegistryString ($base + '/previews/dark.webp')))
$lines.Add('preview_dark_sha256 = "' + (& $hash 'previews/dark.webp') + '"')
$lines.Add('category = ' + (Quote-RegistryString $category))
$lines.Add('widgets = [' + ($widgets -join ', ') + ']')

$outputPath = [IO.Path]::GetFullPath((Join-Path $root $Output))
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $outputPath) | Out-Null
Set-Content -LiteralPath $outputPath -Value $lines -Encoding utf8
Write-Host "생성됨: $outputPath"
