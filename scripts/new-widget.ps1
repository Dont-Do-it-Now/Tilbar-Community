param(
    [Parameter(Mandatory = $true)]
    [string] $WidgetId,
    [string] $WidgetName,
    [string] $Category = "Other",
    [string] $DestinationRoot = "widgets"
)

$ErrorActionPreference = "Stop"
if ($WidgetId -cnotmatch '^[a-z0-9]+(?:-[a-z0-9]+)*$') {
    throw "WidgetId must contain lowercase letters, digits, and hyphens"
}
if ([string]::IsNullOrWhiteSpace($WidgetName)) { $WidgetName = $WidgetId }
# Template fields appear in TOML, JSONC and Rust string literals. Keep them
# compatible with the registry parser's plain single-line string contract.
if ($WidgetName -match '["\\\x00-\x1F\x7F]' -or [string]::IsNullOrWhiteSpace($Category) -or
    $Category -match '["\\\x00-\x1F\x7F]') {
    throw "WidgetName and Category must be plain single-line strings without quotes, backslashes or control characters"
}

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$template = Join-Path $root "sdk/templates/widget"
$destination = [IO.Path]::GetFullPath((Join-Path $root (Join-Path $DestinationRoot $WidgetId)))
if (Test-Path -LiteralPath $destination) {
    throw "Widget destination already exists: $destination"
}

Copy-Item -LiteralPath $template -Destination $destination -Recurse
foreach ($file in Get-ChildItem -LiteralPath $destination -Recurse -File) {
    if ($file.Extension -notin @(".toml", ".rs", ".md", ".jsonc")) { continue }
    $text = Get-Content -Raw -LiteralPath $file.FullName
    # One pass over original tokens: never rewrite characters inserted from
    # the author's widget id, label or category.
    $text = [regex]::Replace($text, 'example-widget|Example widget|example|Other', {
        param($match)
        switch -CaseSensitive ($match.Value) {
            'example-widget' { $WidgetId }
            'Example widget' { $WidgetName }
            'example' { $WidgetId }
            'Other' { $Category }
        }
    })
    Set-Content -LiteralPath $file.FullName -Value $text -Encoding utf8
}

if ($WidgetId -cne "example") {
    Rename-Item -LiteralPath (Join-Path $destination "views/example.jsonc") -NewName "$WidgetId.jsonc"
}

Write-Host "Created community widget: $destination"
Write-Host "Next: add deterministic previews, then run scripts/build.ps1 and scripts/verify.ps1."
