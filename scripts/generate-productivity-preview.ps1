param([string] $OutputDirectory = "widgets/productivity/previews")

$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$outputDirectory = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
$magick = (Get-Command magick -ErrorAction SilentlyContinue).Source
if ([string]::IsNullOrWhiteSpace($magick)) { throw "ImageMagick `magick` command is required" }

function Write-Preview([bool] $Dark, [string] $OutputPath) {
    $background = if ($Dark) { "#171a1c" } else { "#fbfaf5" }
    $surface = if ($Dark) { "#1d2224" } else { "#fffdf8" }
    $border = if ($Dark) { "#364044" } else { "#dedbd1" }
    $text = if ($Dark) { "#f5f3ea" } else { "#242725" }
    $muted = if ($Dark) { "#b8c0ba" } else { "#5e665e" }
    $accent = if ($Dark) { "#9af0b8" } else { "#86b779" }
    $svg = @"
<svg xmlns="http://www.w3.org/2000/svg" width="803" height="154" viewBox="0 0 803 154">
  <rect width="803" height="154" rx="18" fill="$background"/>
  <rect x="9" y="38" width="785" height="76" rx="16" fill="$surface" stroke="$border"/>
  <text x="37" y="84" fill="$text" font-family="Segoe UI, sans-serif" font-size="22" font-weight="600">Calendar</text>
  <text x="390" y="78" fill="$accent" font-family="Segoe UI, sans-serif" font-size="28" font-weight="600">2026-12-10</text>
  <text x="560" y="78" fill="$text" font-family="Segoe UI, sans-serif" font-size="17">Thursday</text>
  <text x="390" y="99" fill="$muted" font-family="Segoe UI, sans-serif" font-size="11">Local time · updates every second</text>
</svg>
"@
    $temp = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-productivity-" + [guid]::NewGuid() + ".svg")
    try { Set-Content -LiteralPath $temp -Value $svg -Encoding utf8; & $magick $temp -quality 90 $OutputPath; if ($LASTEXITCODE -ne 0) { throw "ImageMagick failed" } }
    finally { Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue }
}

New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
Write-Preview $false (Join-Path $outputDirectory "light.webp")
Write-Preview $true (Join-Path $outputDirectory "dark.webp")
Write-Host "생성됨: $outputDirectory\light.webp"
Write-Host "생성됨: $outputDirectory\dark.webp"
