$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$fixtureRoot = Join-Path ([IO.Path]::GetTempPath()) ("tilbar-verify-" + [guid]::NewGuid())
$package = Join-Path $fixtureRoot 'day-timeline'
$script = Join-Path $root 'scripts/verify.ps1'
function Reset-Fixture {
    if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package -Recurse -Force }
    Copy-Item -LiteralPath (Join-Path $root 'widgets/day-timeline') -Destination $package -Recurse
    [IO.File]::WriteAllBytes((Join-Path $package 'extension.wasm'), [byte[]](0,97,115,109,1,0,0,0))
}
function Assert-Rejected([string] $Pattern) {
    try {
        & $script -Package $package | Out-Null
    } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        return
    }
    throw "Verifier accepted invalid package ($Pattern)"
}
$failures = [System.Collections.Generic.List[string]]::new()
function Test-Case([string] $Name, [scriptblock] $Test) {
    try {
        Reset-Fixture
        & $Test
        Write-Host "PASS $Name"
    } catch {
        $failures.Add("$Name : $($_.Exception.Message)")
        Write-Host "FAIL $Name : $($_.Exception.Message)"
    }
}
try {
    New-Item -ItemType Directory -Path $fixtureRoot | Out-Null
    Test-Case 'valid minimal WebAssembly preamble' { & $script -Package $package | Out-Null }
    Test-Case 'reject malformed WebAssembly magic' {
        [IO.File]::WriteAllBytes((Join-Path $package 'extension.wasm'), [byte[]](1,2,3,4,1,0,0,0))
        Assert-Rejected 'WebAssembly'
    }
    Test-Case 'reject truncated WebAssembly preamble' {
        [IO.File]::WriteAllBytes((Join-Path $package 'extension.wasm'), [byte[]](0,97,115,109,1))
        Assert-Rejected 'WebAssembly'
    }
    Test-Case 'reject unsupported WebAssembly version' {
        [IO.File]::WriteAllBytes((Join-Path $package 'extension.wasm'), [byte[]](0,97,115,109,2,0,0,0))
        Assert-Rejected 'WebAssembly'
    }
    Test-Case 'reject mismatched widget declarations' {
        $path = Join-Path $package 'extension.toml'
        $content = Get-Content -Raw -LiteralPath $path
        Set-Content -LiteralPath $path -Value ($content.Replace('name = "day-timeline"', 'name = "unlisted"'))
        Assert-Rejected 'widget declarations'
    }
    Test-Case 'reject duplicate compatibility widget declarations' {
        $path = Join-Path $package 'extension.toml'
        Add-Content -LiteralPath $path -Value "`n[[widget]]`nname = `"day-timeline`""
        Assert-Rejected 'duplicate widget'
    }
    Test-Case 'reject compatibility id supplied only inside widget table' {
        $path = Join-Path $package 'extension.toml'
        $manifest = (Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', '')
        Set-Content -LiteralPath $path -Value ($manifest + "`nid = `"day-timeline`"")
        Assert-Rejected 'extension.toml.*root id'
    }
    Test-Case 'reject duplicate compatibility root id' {
        $path = Join-Path $package 'extension.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', "id = `"day-timeline`"`nid = `"invalid`""))
        Assert-Rejected 'extension.toml.*root id'
    }
    Test-Case 'reject trailing invalid syntax on compatibility root id' {
        $path = Join-Path $package 'extension.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', 'id = "day-timeline" invalid'))
        Assert-Rejected 'extension.toml.*root id'
    }
    Test-Case 'reject duplicate name fields inside a widget table' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('name = "day-timeline"', "name = `"day-timeline`"`nname = `"bad`""))
        Assert-Rejected 'invalid widget name'
    }
    Test-Case 'accept comments on compatibility id and widget name' {
        $path = Join-Path $package 'extension.toml'
        $manifest = (Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', 'id = "day-timeline" # comment').Replace('name = "day-timeline"', 'name = "day-timeline" # comment')
        Set-Content -LiteralPath $path -Value $manifest
        & $script -Package $package | Out-Null
    }
    Test-Case 'reject invalid package id' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('id = "day-timeline"', 'id = "Day-Timeline"'))
        Assert-Rejected 'lowercase letters'
    }
    Test-Case 'reject preview path that is not part of release artifacts' {
        $path = Join-Path $package 'widget.toml'
        Copy-Item -LiteralPath (Join-Path $package 'previews/light.webp') -Destination (Join-Path $package 'previews/alternate.webp')
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('previews/light.webp', 'previews/alternate.webp'))
        Assert-Rejected 'release preview path'
    }
    Test-Case 'reject entry that does not identify a declared widget' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('entry = "day-timeline"', 'entry = "not-declared"'))
        Assert-Rejected 'entry must identify'
    }
    Test-Case 'reject preview directory linked outside package' {
        $inside = Join-Path $package 'previews'
        $outside = Join-Path $fixtureRoot 'external-previews'
        Move-Item -LiteralPath $inside -Destination $outside
        try {
            $kind = if ($IsWindows) { 'Junction' } else { 'SymbolicLink' }
            New-Item -ItemType $kind -Path $inside -Target $outside | Out-Null
            Assert-Rejected 'linked package path'
        } finally {
            if (Test-Path -LiteralPath $inside) { [IO.Directory]::Delete($inside) }
            Remove-Item -LiteralPath $outside -Recurse -Force
        }
    }
    Test-Case 'reject missing view for TOML package' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('viewFormat = "jsonc"', 'viewFormat = "toml"'))
        Assert-Rejected 'required package file is missing'
    }
    Test-Case 'valid TOML view declaration and local file' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('viewFormat = "jsonc"', 'viewFormat = "toml"'))
        Set-Content -LiteralPath (Join-Path $package 'views/day-timeline.toml') -Value 'type = "text"'
        & $script -Package $package | Out-Null
    }
    Test-Case 'reject malformed JSONC view rather than generate package with unusable layout' {
        $path = Join-Path $package 'views/day-timeline.jsonc'
        Set-Content -LiteralPath $path -Value '{ "entry": "root", "nodes": [ }'
        Assert-Rejected 'invalid JSONC view'
    }
    Test-Case 'reject multiple JSONC root documents' {
        $path = Join-Path $package 'views/day-timeline.jsonc'
        Set-Content -LiteralPath $path -Value '{"type":"row"} {"type":"column"}'
        Assert-Rejected 'invalid JSONC view'
    }
    Test-Case 'reject scalar and array JSONC documents' {
        $path = Join-Path $package 'views/day-timeline.jsonc'
        foreach ($content in @('null', '42', '"row"', '[]')) {
            Set-Content -LiteralPath $path -Value $content
            Assert-Rejected 'JSONC view root must be an object'
        }
    }
    Test-Case 'accept JSONC comments and trailing commas with literal slash sequences' {
        $path = Join-Path $package 'views/day-timeline.jsonc'
        Set-Content -LiteralPath $path -Value @'
{
  // fixture comment
  "type": "row",
  "children": [
    { "type": "text", "text": "https://example.test/a/*literal*/", },
  ],
}
'@
        & $script -Package $package | Out-Null
    }
    Test-Case 'reject unsupported view format' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('viewFormat = "jsonc"', 'viewFormat = "unrecognized"'))
        Assert-Rejected 'unsupported viewFormat'
    }
    Test-Case 'reject comment-only required root metadata' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('license =', '# license ='))
        Assert-Rejected 'required manifest field.*license'
    }
    Test-Case 'reject declared runtime that differs from comment' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('runtime = "wasm"', "# runtime = `"wasm`"`nruntime = `"native`""))
        Assert-Rejected 'runtime must be wasm'
    }
    Test-Case 'reject duplicated root version' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('version = "0.1.0"', "version = `"0.1.0`"`nversion = `"0.2.0`""))
        Assert-Rejected 'duplicate manifest field.*version'
    }
    Test-Case 'reject metadata supplied only inside widget table' {
        $path = Join-Path $package 'widget.toml'
        $manifest = (Get-Content -Raw -LiteralPath $path).Replace('version = "0.1.0"', '')
        Set-Content -LiteralPath $path -Value ($manifest + "`nversion = `"0.1.0`"")
        Assert-Rejected 'required manifest field.*version'
    }
    Test-Case 'reject missing explicit permissions' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('permissions = []', '# permissions = []'))
        Assert-Rejected 'required manifest field.*permissions'
    }
    Test-Case 'reject non-array permissions' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('permissions = []', 'permissions = "none"'))
        Assert-Rejected 'permissions must be an array'
    }
    Test-Case 'reject release version containing path separators' {
        $path = Join-Path $package 'widget.toml'
        Set-Content -LiteralPath $path -Value ((Get-Content -Raw -LiteralPath $path).Replace('version = "0.1.0"', 'version = "../0.1.0"'))
        Assert-Rejected 'version must be'
    }
    Test-Case 'accept inline comments and declared permissions' {
        $path = Join-Path $package 'widget.toml'
        $manifest = (Get-Content -Raw -LiteralPath $path).Replace('version = "0.1.0"', 'version = "0.1.0-beta.1+build.2" # test').Replace('permissions = []', 'permissions = ["system.meters", "network.example.test"] # test')
        Set-Content -LiteralPath $path -Value $manifest
        & $script -Package $package | Out-Null
    }
    Test-Case 'reject PNG disguised as WebP at expected dimensions' {
        $path = Join-Path $package 'previews/light.webp'
        & magick -size 803x154 xc:blue "png:$path"
        if ($LASTEXITCODE) { throw "cannot make synthetic PNG fixture" }
        Assert-Rejected 'WebP container'
    }
    Test-Case 'reject trailing bytes after the declared WebP container' {
        $path = Join-Path $package 'previews/dark.webp'
        $bytes = [IO.File]::ReadAllBytes($path)
        [IO.File]::WriteAllBytes($path, [byte[]]($bytes + [byte[]](1,2,3,4)))
        Assert-Rejected 'WebP container size'
    }
    Test-Case 'reject WebP with incorrect dimensions' {
        $path = Join-Path $package 'previews/light.webp'
        & magick -size 803x155 xc:blue "webp:$path"
        if ($LASTEXITCODE) { throw "cannot make synthetic WebP fixture" }
        Assert-Rejected '803x154'
    }
    Test-Case 'reject animated WebP preview with multiple frames' {
        $path = Join-Path $package 'previews/light.webp'
        & magick -delay 10 -size 803x154 xc:blue xc:red -loop 0 "webp:$path"
        if ($LASTEXITCODE) { throw "cannot make synthetic animated WebP fixture" }
        Assert-Rejected '803x154'
    }
    if ($failures.Count) { throw "$($failures.Count) acceptance case(s) failed" }
} finally {
    if (Test-Path -LiteralPath $fixtureRoot) { Remove-Item -LiteralPath $fixtureRoot -Recurse -Force }
}
