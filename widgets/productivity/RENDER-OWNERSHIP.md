# Move owned productivity text into render nodes

The Notes/Todos renderer receives an owned saved-state String and
previously cloned the complete text into its TextInput node just to
check whether the caption should say Saved locally. The state contract
permits up to 64 KiB, so this could duplicate the entire note at each
render. The renderer now checks emptiness first and moves the original
buffer into the input. Empty-state behavior, the exact UTF-8 text,
placeholder, caption and Clear action are unchanged.

The Now Playing renderer similarly moves the owned application name into
its caption when artist is empty; the artist/application combination,
title, play/pause action and unavailable display retain their previous
behavior. Host state/media reads and action calls are unchanged. No
cached state, polling, write operation or native media behavior is added.

## Verification

Actual generated WIT node tests on Rust 1.101.0 / locked wit-bindgen 0.63:
baseline `be46cbe3b64a800dd5755c91a01afd0036c951f0` with the pure renderer
extraction seam and new tests passed 25/27 across the full workspace
(two pointer-identity regressions failed). Candidate 27/27. Tests prove
incoming note and application buffer pointers are transferred unchanged,
including a full 64 KiB saved state, and exact Unicode, empty/whitespace
state, placeholders, labels, buttons and absent media behavior remain.
All six release Wasm packages built with
`cargo build --locked --offline --release --target wasm32-unknown-unknown
--workspace`; no package was committed or released.

## Source-level native render benchmark

An isolated native test harness compiled the real generated WIT Node
types and actual baseline render functions (renamed only) alongside the
candidate, with a System allocator wrapper counting allocation/reallocation
calls and requested bytes. Synthetic strings/Media values are constructed
before the timing and allocation interval, then consumed by the renderer
and its nodes dropped. Exact complete node Debug representations match.
10 warmup batches, 60 alternating paired batches of 64 calls, Rust 1.101.0
optimized, Linux x86-64, CPU affinity 8. Timings are batch-average
nanoseconds per render **with the allocation wrapper enabled**, not
individual latency or host UI timing.

| Fixture | Allocation calls before→after | Requested B/render before→after | P50/P95/P99 ns first run | Repeat |
|---|---:|---:|---|---|
| Note 64 B | 11→10 | 910→846 | 490.14/1366.94/5687.53→476.52/482.94/3012.83 | 267.38/733.88/4870.22→257.05/826.41/16025.52 |
| Note 4 KiB | 11→10 | 4942→846 | 854.56/2180.64/8010.80→618.03/689.27/1219.47 | 850.66/1495.14/2664.53→619.75/1465.72/26543.97 |
| Note 64 KiB | 11→10 | 66382→846 | 7166.72/20202.86/50502.16→2959.14/5593.78/8069.03 | 9570.28/30224.77/45324.94→3668.91/10768.47/29625.53 |
| Media app 32 B | 8→7 | 850→818 | 247.34/732.62/5921.27→238.25/5680.02/14073.72 | 449.12/462.91/1149.80→428.14/435.81/3944.27 |

Each nonempty note removes exactly one allocation of the note's size;
the empty-artist media path removes the application-label allocation.
The 64 KiB case's median decreased repeatedly, with variable short-case
tails; no universal latency gain is claimed. The allocation counter and
timing exclude the host's input buffer, Wasm host integration, native
desktop drawing, CPU/RSS and battery usage. No actual saved notes,
media sessions, desktop or host calls were used.
