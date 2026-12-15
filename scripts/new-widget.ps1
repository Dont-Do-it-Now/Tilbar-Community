param(
    [Parameter(Mandatory = $true)]
    [string] $WidgetId,
    [string] $WidgetName,
    [string] $Category = "Other",
    [string] $DestinationRoot = "widgets"
)

$ErrorActionPreference = "Stop"
if ($WidgetId -notmatch '^[a-z0-9]+(?:-[a-z0-9]+)*$') {
    throw "WidgetId must contain lowercase letters, digits, and hyphens"
}
if ([string]::IsNullOrWhiteSpace($WidgetName)) { $WidgetName = $WidgetId }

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
    $text = $text.Replace("example-widget", $WidgetId)
    $text = $text.Replace("Example widget", $WidgetName)
    $text = $text.Replace("example", $WidgetId)
    $text = $text.Replace("Other", $Category)
    Set-Content -LiteralPath $file.FullName -Value $text -Encoding utf8
}

Write-Host "Created community widget: $destination"
Write-Host "Next: add deterministic previews, then run scripts/build.ps1 and scripts/verify.ps1."
