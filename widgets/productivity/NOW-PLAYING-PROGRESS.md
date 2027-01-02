# Read-only media playback progress

Both Now Playing variants can show elapsed/total time and a native
progress bar when the existing host media reading has a nonzero total
length. The WIT position is in seconds. An absent position or zero total
length preserves the old eight-node layout rather than pretending a
stream has a known duration. A transient elapsed overrun is clamped to
the reported total. Tracks shorter than an hour use MM:SS, and longer
tracks use H:MM:SS for both values, including zero elapsed. Paused media
shows its reported position without inventing playback advancement.

The native progress node is read-only; no seek action, extra media
request, permission, polling, or host API is introduced. Existing Play/
Pause actions, media title/artist/application text, unavailable state,
widget geometry and refresh interval remain unchanged. The three extra
nodes use a full-width progress bar and a row that already spreads its
children apart, avoiding a redundant spacer. Media position availability
depends on what the existing host/provider reports.

## Behavioral comparison

KDE Plasma Media Controller's pinned
[ExpandedRepresentation.qml](https://github.com/KDE/plasma-workspace/blob/53747516c377947afef1213952d5a21f119e9a0f/applets/mediacontroller/ExpandedRepresentation.qml)
(commit `53747516c377947afef1213952d5a21f119e9a0f`, blob
`38d591fa14da740abac76a9e470c9570dc5b735c`) consumes reported position
and length and conditionally formats duration with hours.
Its source notice is LGPL-2.0-or-later and its
[license text](https://github.com/KDE/plasma-workspace/blob/53747516c377947afef1213952d5a21f119e9a0f/LICENSES/LGPL-2.0-or-later.txt)
blob `ec9eedc542140aa47722bd613f727cede093772d` was checked.
Tilbar independently implements a narrower read-only presentation using
its existing WIT; no comparator source or seeking functionality copied.

## Verification and rendering cost

Exact R20 parent `144d7daa42c9ad80c95fa5d3fd70c1be15a4cd90`, Rust
1.101.0. Native WIT-backed tests baseline 19/21 (both progress regressions
failed as expected), final 21/21. Tests cover valid/absent/zero-length
positions, paused state, overrun, hour and u32 extrema, both variants,
unchanged text/actions, and the WIT forward-index/unique-parent contract.
Existing configurable timer, clock, note and window tests remain green.
Actual locked offline Wasm32 Release builds. Widget manifest TOML parsed;
no actual desktop, player, account, media control, or deployment used.

Paired actual native WIT node-construction benchmark, Release, CPU7,
31 alternating samples of 2,000 renders, owned synthetic media fixtures
prepared before timing, exact full-node debug parity for no-session,
missing and zero-length cases. Allocation instrumentation excludes
fixture preparation; old known-position case ignores position, so the
added feature is expected to cost three extra nodes and one time label,
not a like-for-like speedup. P50/P95/P99 microseconds and per-render
allocator bytes/calls. Cases 0 no session; 1 absent position
and no artist; 2 zero length; 3 valid short track; 4 valid long track.

Final:
```
test media_bench::bench_progress ... case=0 µs P50/P95/P99 0.2732/1.4409/2.1465 -> 0.2222/1.0704/1.8378, bytes 867->867, allocations 9->9
case=1 µs P50/P95/P99 0.4310/0.6512/1.2903 -> 0.4138/0.4592/0.4652, bytes 820->820, allocations 7->7
case=2 µs P50/P95/P99 0.6313/0.6773/0.6781 -> 0.6177/0.6601/0.7653, bytes 876->876, allocations 10->10
case=3 µs P50/P95/P99 0.6206/0.6894/1.1956 -> 1.0798/1.1521/1.1702, bytes 876->1200, allocations 10->13
case=4 µs P50/P95/P99 0.3887/0.4479/0.5657 -> 0.8057/0.9853/0.9913, bytes 876->1232, allocations 10->14
```

Repeat:
```
test media_bench::bench_progress ... case=0 µs P50/P95/P99 0.2658/0.4523/0.4906 -> 0.2272/0.4531/0.4859, bytes 867->867, allocations 9->9
case=1 µs P50/P95/P99 0.4113/0.6745/1.7226 -> 0.3681/0.5377/0.7687, bytes 820->820, allocations 7->7
case=2 µs P50/P95/P99 0.3912/0.6569/1.4419 -> 0.4355/0.6373/0.7745, bytes 876->876, allocations 10->10
case=3 µs P50/P95/P99 0.6215/0.6559/0.6670 -> 1.0995/1.2018/1.3316, bytes 876->1200, allocations 10->13
case=4 µs P50/P95/P99 0.5845/0.7056/0.9574 -> 0.9431/1.3696/1.8484, bytes 876->1232, allocations 10->14
```

No-position allocation counts and bytes are unchanged. A prior
four-extra-node implementation used an unnecessary spacer; omitting it
saves 100 allocated bytes per valid-position render (1300→1200 and
1332→1232 bytes). Actual valid-position feature adds 324–356 bytes and
sub-microsecond median cost versus old position-ignoring renderer.
These are synthetic node-building measurements, not real host layout,
idle CPU, player integration or whole-app resource measurements.
