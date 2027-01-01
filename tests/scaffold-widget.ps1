param([switch] $BuildWasm, [ValidateSet("LF", "CRLF")] [string] $LineEnding = "CRLF")
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$fixture = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-scaffold-" + [guid]::NewGuid())
$failures = [System.Collections.Generic.List[string]]::new()
function Test-Case([string] $Name, [scriptblock] $Test) {
    try {
        & $Test
        Write-Host "PASS $Name"
    } catch {
        $failures.Add("$Name : $($_.Exception.Message)")
        Write-Host "FAIL $Name : $($_.Exception.Message)"
    }
}
function Assert-Rejected([scriptblock] $Command, [string] $Pattern) {
    try { & $Command | Out-Null } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        return
    }
    throw "Scaffold accepted invalid input ($Pattern)"
}
try {
    New-Item -ItemType Directory -Force -Path "$fixture/scripts", "$fixture/widgets", "$fixture/sdk/templates" | Out-Null
    foreach ($name in @('new-widget.ps1', 'verify.ps1', 'build.ps1')) {
        Copy-Item -LiteralPath "$root/scripts/$name" -Destination "$fixture/scripts/$name"
    }
    Copy-Item -LiteralPath "$root/sdk/templates/widget" -Destination "$fixture/sdk/templates/widget" -Recurse
    # Exercise a Windows-style checkout even when the contract runs on Linux.
    # The generated content must compare identically for either line ending.
    foreach ($file in Get-ChildItem -LiteralPath "$fixture/sdk/templates/widget" -Recurse -File) {
        $text = [IO.File]::ReadAllText($file.FullName).Replace("`r`n", "`n")
        if ($LineEnding -eq "CRLF") { $text = $text.Replace("`n", "`r`n") }
        [IO.File]::WriteAllText($file.FullName, $text)
    }
    Copy-Item -LiteralPath "$root/sdk/wit" -Destination "$fixture/sdk/wit" -Recurse
    Get-ChildItem -LiteralPath "$root/widgets" -Directory | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination "$fixture/widgets/$($_.Name)" -Recurse
    }
    Copy-Item -LiteralPath "$root/Cargo.toml" -Destination "$fixture/Cargo.toml"
    Copy-Item -LiteralPath "$root/Cargo.lock" -Destination "$fixture/Cargo.lock"
    $scaffold = "$fixture/scripts/new-widget.ps1"
    Test-Case 'uppercase identifier rejected before writing' {
        Assert-Rejected { & $scaffold -WidgetId 'Upper-Case' } 'lowercase'
        if (Test-Path -LiteralPath "$fixture/widgets/Upper-Case") { throw 'invalid destination created' }
    }
    Test-Case 'unsupported string syntax rejected before writing' {
        Assert-Rejected { & $scaffold -WidgetId 'quoted-name' -WidgetName 'A "quoted" name' } 'plain'
        Assert-Rejected { & $scaffold -WidgetId 'slash-name' -WidgetName 'A \ name' } 'plain'
        Assert-Rejected { & $scaffold -WidgetId 'line-name' -Category "bad`ncategory" } 'plain'
        foreach ($id in @('quoted-name', 'slash-name', 'line-name')) {
            if (Test-Path -LiteralPath "$fixture/widgets/$id") { throw 'invalid destination created' }
        }
    }
    & $scaffold -WidgetId 'example-other' -WidgetName 'Other example 예시' -Category 'Other examples'
    $package = "$fixture/widgets/example-other"
    Test-Case 'inserted identifiers and label are not replaced a second time' {
        $manifest = Get-Content -Raw -LiteralPath "$package/widget.toml"
        if ($manifest -cnotmatch '(?m)^id = "example-other"\r?$' -or
            $manifest -cnotmatch '(?m)^entry = "example-other"\r?$' -or
            $manifest -cnotmatch '(?m)^label = \{ en = "Other example 예시" \}\r?$' -or
            $manifest -cnotmatch '(?m)^category = "Other examples"\r?$') { throw 'manifest placeholders changed inserted values' }
        $crate = Get-Content -Raw -LiteralPath "$package/Cargo.toml"
        if ($crate -cnotmatch '(?m)^name = "tilbar-community-example-other"\r?$') { throw 'crate name differs' }
    }
    Test-Case 'fallback view name and content match declared widget' {
        $path = "$package/views/example-other.jsonc"
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'declared view file absent' }
        if (Test-Path -LiteralPath "$package/views/example.jsonc") { throw 'obsolete example view exists' }
        $view = Get-Content -Raw -LiteralPath $path | ConvertFrom-Json
        if ($view.children[0].text -cne 'Other example 예시') { throw 'fallback label differs' }
    }
    Test-Case 'generated renderer references the repository WIT and unchanged label' {
        $source = Get-Content -Raw -LiteralPath "$package/src/lib.rs"
        if ($source -cnotmatch 'path: "../../sdk/wit"' -or $source -cnotmatch 'NodeKind::Text\("Other example 예시"') { throw 'renderer path or label differs' }
        if (-not (Test-Path -LiteralPath "$package/../../sdk/wit" -PathType Container)) { throw 'renderer WIT directory missing' }
    }
    Test-Case 'new crate is a root workspace member' {
        $metadata = & cargo metadata --no-deps --format-version 1 --manifest-path "$package/Cargo.toml"
        if ($LASTEXITCODE) { throw 'cargo metadata rejected scaffold' }
        $data = ($metadata -join "`n") | ConvertFrom-Json
        if ($data.packages.name -cnotcontains 'tilbar-community-example-other') { throw 'scaffold crate not in metadata' }
        if ([IO.Path]::GetFullPath($data.workspace_root) -ne [IO.Path]::GetFullPath($fixture)) { throw 'crate is not in root workspace' }
    }
    Test-Case 'existing destination is never overwritten' {
        $before = (Get-FileHash -LiteralPath "$package/widget.toml").Hash
        Assert-Rejected { & $scaffold -WidgetId 'example-other' -WidgetName 'Changed' } 'already exists'
        if ((Get-FileHash -LiteralPath "$package/widget.toml").Hash -ne $before) { throw 'existing widget modified' }
    }
    Test-Case 'scaffold with synthetic previews passes package verifier' {
        New-Item -ItemType Directory -Force -Path "$package/previews" | Out-Null
        foreach ($name in @('light', 'dark')) {
            & magick -size 803x154 xc:blue "webp:$package/previews/$name.webp"
            if ($LASTEXITCODE) { throw 'preview fixture failed' }
        }
        if ($BuildWasm) {
            & "$fixture/scripts/build.ps1" -Package 'example-other'
        } else {
            [IO.File]::WriteAllBytes("$package/extension.wasm", [byte[]](0,97,115,109,1,0,0,0))
        }
        & "$fixture/scripts/verify.ps1" -Package $package | Out-Null
    }
    if ($failures.Count) { throw "$($failures.Count) scaffold contract(s) failed" }
} finally {
    if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Recurse -Force }
}
