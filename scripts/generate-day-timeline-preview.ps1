param(
    [string] $OutputDirectory = "widgets/day-timeline/previews"
)

$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$outputDirectory = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
$magick = (Get-Command magick -ErrorAction SilentlyContinue).Source
if ([string]::IsNullOrWhiteSpace($magick)) {
    throw "ImageMagick `magick` command is required to write WebP previews"
}

function Write-Preview([bool] $Dark, [string] $OutputPath) {
    $background = if ($Dark) { "#171a1c" } else { "#fbfaf5" }
    $surface = if ($Dark) { "#1d2224" } else { "#fffdf8" }
    $border = if ($Dark) { "#364044" } else { "#dedbd1" }
    $text = if ($Dark) { "#f5f3ea" } else { "#242725" }
    $muted = if ($Dark) { "#b8c0ba" } else { "#5e665e" }
    $track = if ($Dark) { "#555f5d" } else { "#e5e1d8" }
    $accent = if ($Dark) { "#9af0b8" } else { "#86b779" }
    $pill = if ($Dark) { "#315644" } else { "#d9edcf" }
    $svg = @"
<svg xmlns="http://www.w3.org/2000/svg" width="803" height="154" viewBox="0 0 803 154">
  <rect width="803" height="154" rx="18" fill="$background"/>
  <rect x="9" y="38" width="785" height="76" rx="16" fill="$surface" stroke="$border"/>
  <text x="37" y="84" fill="$text" font-family="Segoe UI, sans-serif" font-size="22" font-weight="600">Day Timeline</text>
  <line x1="258" y1="78" x2="756" y2="78" stroke="$track" stroke-width="5" stroke-linecap="round"/>
  <line x1="258" y1="78" x2="519" y2="78" stroke="$accent" stroke-width="5" stroke-linecap="round"/>
  <circle cx="519" cy="78" r="7" fill="$accent" stroke="$surface" stroke-width="3"/>
  <rect x="479" y="45" width="80" height="24" rx="12" fill="$pill"/>
  <text x="519" y="62" text-anchor="middle" fill="$text" font-family="Segoe UI, sans-serif" font-size="14" font-weight="600">12:34</text>
  <g fill="$muted" font-family="Segoe UI, sans-serif" font-size="11">
    <text x="258" y="101" text-anchor="middle">00:00</text>
    <text x="382" y="101" text-anchor="middle">06:00</text>
    <text x="507" y="101" text-anchor="middle">12:00</text>
    <text x="631" y="101" text-anchor="middle">18:00</text>
    <text x="756" y="101" text-anchor="middle">24:00</text>
  </g>
</svg>
"@
    $temp = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-day-timeline-" + [guid]::NewGuid() + ".svg")
    try {
        Set-Content -LiteralPath $temp -Value $svg -Encoding utf8
        & $magick $temp -quality 90 $OutputPath
        if ($LASTEXITCODE -ne 0) {
            throw "ImageMagick failed for $OutputPath"
        }
    }
    finally {
        Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
    }
}

New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
Write-Preview $false (Join-Path $outputDirectory "light.webp")
Write-Preview $true (Join-Path $outputDirectory "dark.webp")
Write-Host "생성됨: $outputDirectory\light.webp"
Write-Host "생성됨: $outputDirectory\dark.webp"
