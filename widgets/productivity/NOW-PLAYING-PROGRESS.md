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

## Distinguish unavailable playback from an empty session

The host's WIT `media-now` returns a result containing an optional
media object. The previous widget collapsed a read failure and an
empty response, labeled both “No media playing / Windows media session
unavailable,” and provided a Play button despite having no visible
player. It now explicitly distinguishes:

- successful read, no media: **No media playing / No active media session**;
- unsuccessful read: **Media session unavailable / Playback information unavailable**.

Neither state shows a playback control or fabricated progress. Raw
provider diagnostic strings are not rendered in the desktop widget.
Available media retains its exact prior title, artist/application,
optional progress and Play/Pause nodes/actions. A previously available
player can still disappear asynchronously; the host remains
authoritative when an existing button action is dispatched.

The same pinned KDE Plasma comparator above also uses
[main.qml](https://github.com/KDE/plasma-workspace/blob/53747516c377947afef1213952d5a21f119e9a0f/applets/mediacontroller/main.qml)
blob `8b09df155865754b9c2f7e034ea7f2f95710482c` (LGPL-2.0-or-later)
to derive playback capabilities from the current player, defaulting
to false when there is no player. Its expanded UI conditions the
Play/Pause control on reported capability. Tilbar independently
suppresses controls for no readable media; it does not introduce
capability fields or copy the comparator code.

The existing extension manifest grants media read and windows access,
but does not list the WIT contract's separate media-control
permission. This candidate does not broaden existing privileges or
claim that active Play/Pause actions work in an installed host.
The pre-existing active action dispatch is unchanged. No live media
control, network request, new permissions, dependency or deployment.

### Verification

Exact R21 baseline `3aa1b269a413aa7076476da81acd1dfe9661e842`,
Rust 1.101.0: new no-session regression failed (21/22), final two
result-state tests and existing suite pass 23/23. Actual WIT-backed
nodes validate both variants, empty/error text, no action/progress,
private diagnostic omission, and active output parity. Actual locked
offline Wasm32 Release build succeeds. A real desktop/player and its
permission gate were not exercised.

Actual prior/current native WIT renderer Release CPU7, 31 alternating
samples of 2,000 synthetic renders, fixture preparation excluded.
Full exact active node tree equality across cases 1–4. Empty and error
states intentionally differ. P50/P95/P99 µs and allocator bytes/calls
per render. Cases: 0 empty, 1 absent position/no artist, 2 zero length,
3 valid short, 4 valid long, 5 provider error.

Final:
```
test media_bench::bench_progress ... case=0 µs P50/P95/P99 0.2629/0.9166/0.9465 -> 0.2412/0.3359/0.3696, bytes 867->749, allocations 9->7
case=1 µs P50/P95/P99 0.2952/0.5699/0.7512 -> 0.2882/0.5125/0.7545, bytes 820->820, allocations 7->7
case=2 µs P50/P95/P99 0.3474/0.4679/0.4928 -> 0.3957/0.5538/1.0004, bytes 876->876, allocations 10->10
case=3 µs P50/P95/P99 0.6888/0.9969/1.5074 -> 0.8210/1.2930/1.2986, bytes 1200->1200, allocations 13->13
case=4 µs P50/P95/P99 0.8963/1.3767/1.4161 -> 0.9179/1.1186/1.3102, bytes 1232->1232, allocations 14->14
case=5 µs P50/P95/P99 0.2637/0.4708/0.6669 -> 0.2450/0.4748/0.5082, bytes 867->767, allocations 9->7
```

Repeat:
```
test media_bench::bench_progress ... case=0 µs P50/P95/P99 0.2198/0.3242/0.3477 -> 0.2219/0.3193/0.3207, bytes 867->749, allocations 9->7
case=1 µs P50/P95/P99 0.3555/0.6547/0.6884 -> 0.2829/1.0852/1.2375, bytes 820->820, allocations 7->7
case=2 µs P50/P95/P99 0.4757/0.7608/1.3229 -> 0.4766/0.9217/0.9502, bytes 876->876, allocations 10->10
case=3 µs P50/P95/P99 0.9621/18.6323/29.8228 -> 1.1268/3.1444/25.3948, bytes 1200->1200, allocations 13->13
case=4 µs P50/P95/P99 1.0972/2.8466/10.7378 -> 0.9458/2.6524/17.4040, bytes 1232->1232, allocations 14->14
case=5 µs P50/P95/P99 0.3191/0.5282/0.8291 -> 0.2509/0.4366/0.6807, bytes 867->767, allocations 9->7
```

Empty and error state allocation drops by 118 and 100 bytes
respectively (two fewer allocations per render). Active node
allocation and actions are unchanged; medians vary by small absolute
sub-microsecond amounts, and shared-machine tails are noisy.
No universal runtime performance or idle CPU claim.
