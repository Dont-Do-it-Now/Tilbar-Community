# Independent meters and top process rows

The Top CPU, Top RAM and Day Progress widgets now render independently
of the system meters snapshot. The process lists retain the three visible
rows in host order for ties, instead of allocating scratch space and
sorting every process. CPU ordering continues to use `f32::total_cmp`.

## Synthetic source-level validation

Run `python tests/system-meters-source.py widgets/system-meters/src/lib.rs /tmp/system-meters-tests.rs`
from the repository root, then compile/run the generated Rust test file
as documented in the script. This extracts the actual widget functions
and substitutes only generated WIT host types/imports. It does not access
desktop state or invoke the actual WIT host. Baseline tests against
`da180cdd3b5cf5f4040881dddd135eabd0bc6e0f`: 2 passed, 1 failed
(Top CPU hidden by unavailable scalar snapshot). Fixed: 4 passed
(including the source's stable ranking test). Full Wasm needs the
wit-bindgen dependencies; the offline environment lacks the macro crate.

Local release-mode Rust 1.101.0 source-render timing, synthetic process
names and readings, 15 warmups and 40 alternated baseline/fixed samples.
Fixture allocation excluded. Milliseconds, P50/P95/P99, allocation bytes
requested during render (including reallocations):

| Widget/process count | Before P50/P95/P99 | After P50/P95/P99 | Bytes before → after |
|---|---|---|---|
| CPU 64 | .002204/.004188/.005440 | .001834/.002695/.004208 | 2083 → 2083 |
| RAM 64 | .002115/.002305/.004098 | .001303/.002003/.002575 | 2083 → 2083 |
| CPU 4096 | .202188/.260165/.360933 | .078216/.140281/.143759 | 165923 → 2083 |
| RAM 4096 | .133999/.230790/.308084 | .077244/.160460/.183322 | 165923 → 2083 |

These are isolated widget rendering figures, not whole-desktop resource
usage or an observed native/Wasm runtime result.
