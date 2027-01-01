# Contributing a widget

## 1. Create a package

The recommended starting point is:

```powershell
pwsh ./scripts/new-widget.ps1 -WidgetId focus-timer -WidgetName "Focus Timer" -Category Productivity
```

The command refuses to overwrite an existing package and keeps the package,
compatibility manifest, crate, entry identifiers and fallback view filename
aligned. Widget IDs must be lowercase; labels and categories support
Unicode and spaces but must be plain single-line strings without quotes,
backslashes or control characters. Packages created under `widgets/` enter
the root Cargo workspace automatically, and the WIT reference points to the
repository SDK. The scaffold does not generate or publish previews.

Copy `sdk/templates/widget` to `widgets/<widget-id>`. Keep the package id,
the compatibility `extension.toml` id, and the WASM crate name aligned.

The template includes a `Cargo.toml`, a minimal WIT implementation, and a
fallback view. Add deterministic light/dark previews before opening the pull
request.

The repository currently includes `day-timeline` and `system-meters` as
reference packages; new packages should follow their manifest and source
layout without copying provider credentials.

Declare every widget in `widget.toml` and `extension.toml`. Network, local,
file, device, and system capabilities must be declared before the package can
be accepted.

## 2. Build and verify

From the repository root:

```powershell
pwsh ./scripts/build.ps1 -Package <widget-id>
pwsh ./scripts/verify.ps1 -Package ./widgets/<widget-id>
```

The package must include its WASM component, compatibility manifest, declared
view source, and deterministic light/dark previews. The verifier also checks
the core WebAssembly v1 header and requires unique, matching widget names
in both manifests. Keep the template’s required package metadata as unique,
plain single-line quoted root fields (not comments or widget table fields),
use a release-safe semantic version, and explicitly declare the root
`permissions = []` list even when no capabilities are required. Nonempty
permission lists use single-line quoted identifiers. The entry must name a declared widget and each declared
JSONC/TOML view must exist with the matching extension. Preview paths must be
`previews/light.webp` and `previews/dark.webp`, the exact files hashed by the
release manifest and registry. Each preview must be a single 803×154 WebP
image, with matching RIFF container length and no trailing bytes. CI checks
the committed previews that the release job hashes before testing optional
preview regeneration. Linked artifact paths (symbolic links or
Windows junctions) are rejected. These checks do not validate the entire
Wasm module, full TOML/view syntax, permission enforcement, or Tilbar runtime. Run the offline rejection tests with
`pwsh ./tests/verify-package.ps1`.

Day Timeline previews can be regenerated with:

```powershell
pwsh ./scripts/generate-day-timeline-preview.ps1
```

## 3. Submit

Open a pull request with the widget source, manifest, previews, and a short
description of the data source. CI builds every widget package and rejects
missing files or paths that leave the package directory.

Registry entries are added only after the tagged release produces immutable
asset hashes. A registry entry must never point at an unverified or mutable
development build.

For a verified release, generate a registry fragment with:

```powershell
pwsh ./scripts/write-registry-entry.ps1 -Package day-timeline -BaseUrl https://example.org/community
```

Submit the fragment only when the immutable GitHub release or Pages paths
already exist. After the community registry is deployed, add its HTTPS
`registry.toml` URL to Tilbar's `registries` setting; the Widget Gallery then
loads package cards and their verified previews.
