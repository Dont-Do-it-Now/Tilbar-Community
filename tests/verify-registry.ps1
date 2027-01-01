$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$fixture = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-registry-" + [guid]::NewGuid())
$package = "$fixture/widgets/day-timeline"
$output = "$fixture/registry/entry.toml"
$failures = [System.Collections.Generic.List[string]]::new()
function Reset-Fixture {
    if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package -Recurse -Force }
    Copy-Item -LiteralPath "$root/widgets/day-timeline" -Destination $package -Recurse
    [IO.File]::WriteAllBytes("$package/extension.wasm", [byte[]](0,97,115,109,1,0,0,0))
    if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output -Force }
}
function Write-Entry([string] $Base = 'https://example.test/releases') {
    & "$fixture/scripts/write-registry-entry.ps1" -Package 'day-timeline' -BaseUrl $Base -Output 'registry/entry.toml'
}
function Assert-Rejected([scriptblock] $Command, [string] $Pattern) {
    try { & $Command | Out-Null } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        if (Test-Path -LiteralPath $output) { throw 'invalid registry output was written' }
        return
    }
    throw "Registry accepted invalid input ($Pattern)"
}
function Test-Case([string] $Name, [scriptblock] $Test) {
    try { Reset-Fixture; & $Test; Write-Host "PASS $Name" }
    catch { $failures.Add("$Name : $($_.Exception.Message)"); Write-Host "FAIL $Name : $($_.Exception.Message)" }
}
try {
    New-Item -ItemType Directory -Force -Path "$fixture/scripts", "$fixture/widgets" | Out-Null
    foreach ($name in @('write-registry-entry.ps1','write-release-manifest.ps1','verify.ps1')) {
        Copy-Item -LiteralPath "$root/scripts/$name" -Destination "$fixture/scripts/$name"
    }
    Test-Case 'valid registry includes actual content hash' {
        Write-Entry | Out-Null
        $hash = (Get-FileHash -LiteralPath "$package/extension.wasm" -Algorithm SHA256).Hash.ToLowerInvariant()
        $text = Get-Content -Raw -LiteralPath $output
        if ($text -notmatch [regex]::Escape("wasm_sha256 = `"$hash`"")) { throw 'Wasm hash differs' }
    }
    Test-Case 'declared entry widget determines the gallery name and description' {
        $path = "$package/widget.toml"
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('entry = "day-timeline"', 'entry = "second"'))
        Add-Content -LiteralPath $path -Value @'
[[widget]]
name = "second"
label = { en = "Second Widget" }
description = { en = "Default description" }
width = 300
height = 154
'@
        Add-Content -LiteralPath "$package/extension.toml" -Value "`n[[widget]]`nname = `"second`""
        Copy-Item -LiteralPath "$package/views/day-timeline.jsonc" -Destination "$package/views/second.jsonc"
        Write-Entry | Out-Null
        $text = Get-Content -Raw -LiteralPath $output
        if ($text -cnotmatch '(?m)^name = "Second Widget"\r?$' -or $text -cnotmatch '(?m)^description = "Default description"\r?$') { throw 'gallery metadata ignored declared entry' }
    }
    Test-Case 'reject corrupt package before generating registry' {
        [IO.File]::WriteAllBytes("$package/extension.wasm", [byte[]](1,2,3,4,5,6,7,8))
        Assert-Rejected { Write-Entry } 'WebAssembly'
    }
    Test-Case 'reject non-HTTPS or ambiguous base URLs' {
        foreach ($url in @('http://example.test/releases','https://example.test/releases?query=1','https://reader@example.test/releases','https://example.test/releases#fragment')) {
            Assert-Rejected { Write-Entry $url } 'HTTPS base URL'
        }
    }
    Test-Case 'reject invalid explicit dimension rather than silently substituting' {
        $path = "$package/widget.toml"
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('width = 803', 'width = -2'))
        Assert-Rejected { Write-Entry } 'width'
    }
    Test-Case 'quoted localized name is encoded without truncation' {
        $path = "$package/widget.toml"
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('label = { en = "Day Timeline" }', 'label = { ko = "한글", en = "A \"quoted\" name" }'))
        Write-Entry | Out-Null
        $text = Get-Content -Raw -LiteralPath $output
        if ($text -cnotmatch [regex]::Escape('name = "A \"quoted\" name"')) { throw 'escaped gallery label was truncated' }
    }
    Test-Case 'widget table marker in a comment does not create a phantom entry' {
        $path = "$package/widget.toml"
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('[[widget]]', "# [[widget]] is a comment`n[[widget]]"))
        Write-Entry | Out-Null
        $text = Get-Content -Raw -LiteralPath $output
        if ($text -notmatch 'id = "day-timeline"') { throw 'widget missing' }
    }
    Test-Case 'release manifest hashes only validated artifacts' {
        & "$fixture/scripts/write-release-manifest.ps1" -Output 'registry/entry.toml' | Out-Null
        $hash = (Get-FileHash -LiteralPath "$package/extension.wasm" -Algorithm SHA256).Hash.ToLowerInvariant()
        $text = Get-Content -Raw -LiteralPath $output
        if ($text -notmatch [regex]::Escape("extension_wasm_sha256 = `"$hash`"")) { throw 'release manifest Wasm hash differs' }
    }
    Test-Case 'release manifest rejects corrupt package before writing output' {
        [IO.File]::WriteAllBytes("$package/extension.wasm", [byte[]](1,2,3,4,5,6,7,8))
        Assert-Rejected { & "$fixture/scripts/write-release-manifest.ps1" -Output 'registry/entry.toml' } 'WebAssembly'
    }
    Test-Case 'release manifest rejects ID mismatched with package path' {
        $path = "$package/widget.toml"
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', 'id = "different-package"'))
        Assert-Rejected { & "$fixture/scripts/write-release-manifest.ps1" -Output 'registry/entry.toml' } 'id does not match'
    }
    if ($failures.Count) { throw "$($failures.Count) registry contract(s) failed" }
} finally {
    if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Recurse -Force }
}
