# Apps and Recently Opened widget render

The window-list display previously treated a failed host observation like a
successful empty window list. This made an unavailable list appear to mean
that no window was open. A failed observation now says "Window list
unavailable", without displaying provider diagnostic text. The existing
"No visible windows" caption still indicates a successful observation with
no nonempty titles.

The renderer also no longer clones the caption when exactly one title is
visible: transfer that owned string directly to the caption. Multi-title
joining, first-three nonempty title selection, source ordering, whitespace,
icons, and both widget labels remain unchanged. No host imports, requests,
permissions, settings, refresh policy, window actions or release metadata
were changed.

## Verification

Exact parent `0ef2344bbb5f14f2c45c43fbadfcaf77b74c2422`, Rust 1.101.0,
locked/offline workspace using actual generated WIT bindings. The baseline
uses a behavior-equivalent test seam taking the host result without making
any host call. All three new tests (single-title pointer identity, failed vs
successful-empty observation, and exact successful first-three display)
run against the production renderer: **35/37 baseline → 37/37 candidate**.
The two baseline failures were pointer identity and the wrong failure
caption. The entire six-widget release WASM workspace builds offline.
2,000 seeded successful inputs (empty, whitespace, Korean, emoji, embedded
newlines, duplicates, up to 14 titles), both variants, exact full generated
Node debug trees: **2,000/2,000**. The changed failure branch is deliberately
not included in the unchanged-output comparison.

## Microbenchmark

Actual generated WIT renderer, native release `opt-level=s`, synthetic owned
WindowInfo lists constructed before measurement; fixtures are consumed by
the real renderer, with node output and deallocation included. Baseline
logic from the exact parent, in the same test binary. Allocation instrumented
separately; counters disabled in timing passes. ABBA, 32 warm-up renders,
120 measured batches (512 renders per batch, 128 for the 64 KiB stress
fixture); each returned full caption length was consumed, checksums matched.
One unpinned run and one logical-CPU8 repeat. P50/P95/P99 nanoseconds per
render; requested bytes and alloc/realloc calls per render.

| Fixture | Run | A1 / A2 P50/P95/P99 | B1 / B2 P50/P95/P99 | A → B bytes / calls |
|---|---|---|---|---|
| Empty | Unpinned | 134.80/562.52/2124.53 ; 137.41/347.66/794.95 | 132.69/1330.11/4330.01 ; 132.49/687.87/1612.10 | 621 → 621 / 6 → 6 |
| Empty | CPU8 | 135.45/353.38/510.76 ; 256.91/317.43/386.41 | 234.70/314.96/443.64 ; 249.63/316.22/357.29 | 621 → 621 / 6 → 6 |
| One 32-byte title | Unpinned | 181.36/609.76/2936.44 ; 181.34/1161.44/2174.33 | 154.74/456.89/1595.34 ; 154.70/734.62/2225.83 | 635 → 603 / 6 → 5 |
| One 32-byte title | CPU8 | 339.50/411.55/425.11 ; 332.91/403.77/426.03 | 297.26/369.38/447.65 ; 292.60/353.71/387.05 | 635 → 603 / 6 → 5 |
| One 4 KiB title | Unpinned | 356.49/1286.49/2348.05 ; 381.20/3918.36/6361.95 | 184.74/2202.06/6385.91 ; 253.64/781.74/3431.50 | 4699 → 603 / 6 → 5 |
| One 4 KiB title | CPU8 | 586.28/662.16/738.79 ; 595.47/702.82/728.47 | 320.35/389.15/465.99 ; 325.10/422.37/551.52 | 4699 → 603 / 6 → 5 |
| One 64 KiB title (stress) | Unpinned | 9924.62/26114.17/34338.05 ; 10349.01/14027.62/17608.09 | 3458.20/10646.28/108680.73 ; 3420.79/4464.46/6884.31 | 66139 → 603 / 6 → 5 |
| One 64 KiB title (stress) | CPU8 | 8822.08/9973.53/10398.32 ; 8823.41/10192.07/10486.69 | 3236.84/3820.68/4900.75 ; 3183.62/4094.63/32957.16 | 66139 → 603 / 6 → 5 |
| Three 32-byte titles (plus empty/ignored) | Unpinned | 569.82/689.42/737.73 ; 565.34/640.63/684.06 | 564.79/678.21/721.35 ; 571.89/688.46/725.48 | 707 → 707 / 6 → 6 |
| Three 32-byte titles (plus empty/ignored) | CPU8 | 546.79/621.69/662.71 ; 557.67/628.60/691.08 | 545.30/638.81/687.77 ; 545.48/646.13/678.60 | 707 → 707 / 6 → 6 |
| Three 4 KiB titles | Unpinned | 1203.74/1391.08/1545.06 ; 1317.15/4644.90/74939.16 | 1232.78/1507.24/1765.42 ; 1379.68/1628.09/2064.06 | 12899 → 12899 / 6 → 6 |
| Three 4 KiB titles | CPU8 | 1142.24/1270.33/1522.29 ; 1165.54/1281.41/1317.92 | 1146.19/1307.57/1360.38 ; 1133.14/1270.51/1330.79 | 12899 → 12899 / 6 → 6 |

An earlier fixed-size stack join prototype did not reduce multi-title
allocations (the original iterator can reuse storage) and had some
multi-title latency regressions, so it was discarded. The final
implementation retains the original multi-title collection/join path and
only special-cases the lone owned title. Multi-title latency is roughly
unchanged in the pinned repeat; empty/short-tail timing is noisy. Single
title allocation savings are exact, and the measured 64 KiB stress case
is not a claim about typical Windows title size or desktop-wide resource
use. No actual host observations, desktop state, input, network, accounts
or settings were used.
