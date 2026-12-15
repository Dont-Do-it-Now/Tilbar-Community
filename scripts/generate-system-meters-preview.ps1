param(
    [string] $OutputDirectory = "widgets/system-meters/previews"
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
    $svg = @"
<svg xmlns="http://www.w3.org/2000/svg" width="803" height="154" viewBox="0 0 803 154">
  <rect width="803" height="154" rx="18" fill="$background"/>
  <rect x="9" y="38" width="785" height="76" rx="16" fill="$surface" stroke="$border"/>
  <text x="37" y="84" fill="$text" font-family="Segoe UI, sans-serif" font-size="22" font-weight="600">System Meters</text>
  <g fill="$muted" font-family="Segoe UI, sans-serif" font-size="12">
    <text x="286" y="63">CPU</text>
    <text x="452" y="63">RAM</text>
    <text x="615" y="63">Network</text>
  </g>
  <g stroke="$track" stroke-width="7" stroke-linecap="round">
    <line x1="286" y1="83" x2="412" y2="83"/>
    <line x1="452" y1="83" x2="578" y2="83"/>
    <line x1="615" y1="83" x2="741" y2="83"/>
  </g>
  <g stroke="$accent" stroke-width="7" stroke-linecap="round">
    <line x1="286" y1="83" x2="343" y2="83"/>
    <line x1="452" y1="83" x2="530" y2="83"/>
    <line x1="615" y1="83" x2="651" y2="83"/>
  </g>
  <g fill="$muted" font-family="Segoe UI, sans-serif" font-size="11">
    <text x="286" y="103">45%</text>
    <text x="452" y="103">62%</text>
    <text x="615" y="103">↓ 8.2 · ↑ 1.4 MiB/s</text>
  </g>
</svg>
"@
    $temp = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-system-meters-" + [guid]::NewGuid() + ".svg")
    try {
        Set-Content -LiteralPath $temp -Value $svg -Encoding utf8
        & $magick $temp -quality 90 $OutputPath
        if ($LASTEXITCODE -ne 0) { throw "ImageMagick failed for $OutputPath" }
    }
    finally {
        Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
    }
}

New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
Write-Preview $false (Join-Path $outputDirectory "light.webp")
Write-Preview $true (Join-Path $outputDirectory "dark.webp")
