# Keep developer widget readings independent

The WIT contract in `sdk/wit/extension.wit` says a fetched callback
causes the extension's widgets to render again. The extension previously
kept a single value, error and timestamp regardless of the requested
widget. A successful profile reply could therefore label its repository
and follower counts as GitHub Activity or LeetCode, and the first
rendered widget's global cooldown prevented other widgets from fetching.

The guest now has exactly three reading slots: GitHub/GitHub Overview
share one profile endpoint and value, Activity has its own, and
LeetCode has its own. A request ID is tied to its query kind, so each
reply and failure updates only its own slot. Settings changes clear all
slots and in-flight tracking; stale request IDs are still ignored.
If a refresh fails after a valid reply, the previous value remains
available but its caption says Last reading. The prior value of another
widget is never used. Recovery clears the marker. Provider errors use
the corresponding provider label.

Render-driven scheduling remains bounded to one tracked in-flight
request across the extension between settings resets. A 60-second
cooldown is applied to each *distinct visible query*, measured from
request initiation and refreshed at completion (including failures).
Even a long-running reply cannot instantly monopolize the next render
turn. GitHub and Overview do not duplicate the profile fetch. If all
three distinct widget queries are visible, each can now obtain its own
reading, up to three requests per 60 seconds rather than the broken
one global request. No additional background timer, host permission,
external endpoint, authentication or dependency was added. Existing
setting key, methods, bodies and URLs stay unchanged; the actual
providers and host re-render scheduling were not exercised.

## Verification

Exact parent `16e2e472e39002d5d43dea4dbacf8153bbed5f75`; developer
source blob `01a2249718cb3f78ad59c70d5b9e92800905f980` and WIT blob
`1f1e6468894a838aa4e3f4886fa3443cddc21e47` verified. The WIT file is
unchanged. Actual Rust 1.101 WIT-backed native tests used only
injected synthetic request/response fixtures. Original developer suite
1/1; new cross-widget and local failure assertions red 1/3 (profile
counts shown in Activity), then green 5/5. Tests cover all three response
schemas, profile alias, stale data marker and recovery, independent
failure, serialized fetches, slow completion, cooldown boundary,
overflow/reversed clock, old request ID and settings reset.

Actual locked offline `cargo test --workspace` passed 50/50 including
all 25 productivity tests (timer, media progress and empty/failure
states); locked offline Release build of every workspace package for
`wasm32-unknown-unknown` passed. No live API request, account,
network/device/performance or native desktop interaction; no claim
that remote provider schemas are currently available. The isolation
fix restores correctness; it is not a measured latency or CPU speedup.

```sh
cargo test --workspace --locked --offline
cargo build --workspace --target wasm32-unknown-unknown --release --locked --offline
```
