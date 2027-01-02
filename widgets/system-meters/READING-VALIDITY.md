# Distinguishing unavailable and idle readings

The WIT meter contract explicitly allows absent first CPU and network
readings; it describes CPU fractions in [0, 1] and battery percentages in
[0, 100]. Previously missing CPU/network readings appeared as measured
zero, nonfinite or out-of-range CPU values could reach a progress bar or
the Top CPU list, inconsistent RAM totals appeared as valid, and oversized
battery percentages could reach specialized meter nodes.

The snapshot renderer now keeps these cases distinct:

- CPU: absent first value waits for a reading; nonfinite/out-of-range
  values show unavailable; genuine zero is still 0%.
- Network: both absent wait; partial or invalid directions show `--`
  without hiding the other measured direction. Valid zero remains distinct;
  see adaptive rate display below.
- RAM: zero total or used bytes above total are unavailable.
- Battery: invalid percentages render unavailable with a safe fraction;
  all four specialized styles remain intact. A machine without a
  battery retains the existing No battery label.
- Top CPU: invalid CPU fractions do not rank above measured processes.
  Valid CPU rows retain stable sort order; Top RAM still considers those
  same processes independently.

The pure renderer takes the actual generated WIT snapshot type. The guest
uses the same host call; no polling interval, host permissions, command,
device API or persistent settings are changed.

## Verification

Rust 1.101.0, actual locked offline workspace with wit-bindgen 0.63.
Baseline `07f60a14bfca2452f8cc1022815cc7a6ca007e9b` with the snapshot
extraction seam and new tests (otherwise original behavior) passed 17/23
workspace tests; the six expected system-meter regression tests failed.
Candidate passed 23/23, including actual WIT node labels/fractions,
four specialized styles, partial network, finite bounds, signed zero,
inconsistent counts, and valid CPU/RAM ranking against stable reference
sorts. The prior 17 other-widget tests are unchanged.

All six release Wasm packages built from the same locked workspace:
`cargo build --locked --offline --release --target wasm32-unknown-unknown
--workspace`. No generated package was committed or released, and no host
process list, live meter, desktop, hardware, account or network was read.

## Valid-data performance control

A separate pure Rust synthetic harness compares the exact prior and new
Top CPU/RAM function source with equivalent ProcessUsage record fields
(no WIT host operation). Both consume the same 4096 valid process rows
and produce exactly matching visible identities/order on every invocation.
Linux x86-64 Rust 1.101.0 optimized, CPU affinity 7, 20 warmups per path
and 80 alternating paired samples; input creation is outside timing,
ranking and consumed-row deallocation are included.

| Path | P50/P95/P99 ns prior→candidate (first) | Repeat |
|---|---|---|
| Top CPU | 55254/300282/1325654→56496/247955/423133 | 78838/166181/4808541→83496/311504/2926925 |
| Top RAM | 70642/2013414/4759950→53801/1276642/36470287 | 73958/178775/5592501→78838/547837/7032258 |

CPU validation has a small median cost (~2–6% in these runs); RAM ranking
is semantically unchanged and timings are noisy. A prototype that
specialized the iterator path did not improve the CPU median and was
discarded. No speed, allocation, measured host CPU or battery-life gain is
claimed for this correctness change. The benchmark excludes invalid
measurements so omitted rows cannot inflate the result.


## Adaptive network rate display

The actual WIT `meters.received` and `meters.sent` contract is bytes
per second. The previous fixed division by 1,048,576 and one decimal
could report nonzero traffic as 0.0 (e.g. 64 B/s and 2 KiB/s both
displayed as zero); the label MB/s also incorrectly named a binary
scale. Each direction now independently uses IEC B/s, KiB/s, MiB/s,
GiB/s, TiB/s, PiB/s or EiB/s. Genuine signed zero is 0 B/s;
positive readings below one tenth show <0.1 B/s, and finite extreme
values use bounded scientific notation at the largest unit. Both
absent still mean Waiting for first reading, and each absent,
negative or nonfinite direction remains -- without hiding its peer.

The guest formats directly into one caption String and retains the
same meter node tree and host snapshot. No new polling, permission,
device/network access, setting, endpoint or dependency. This is
a display reliability fix, not a measured performance claim.

Exact parent `776b8554d679841200e3641e55faab5fd274ec91`; original
meter source blob `bd8126f23534e3d4e9167b5ec04dfe4217344143`,
unchanged WIT blob `1f1e6468894a838aa4e3f4886fa3443cddc21e47`.
Actual Rust 1.101 WIT-backed meter tests 6/6 original; new low-rate
fixture red 6/7 (left ↓ 0.0 · ↑ 0.0 MB/s instead of independently
scaled rates); candidate 8/8. Cases cover low positive and signed
zero, unit boundaries, mixed direction scales, partial/invalid data
and bounded finite extrema. All 52/52 locked offline workspace tests
and locked Release wasm32-unknown-unknown build of all six packages
passed, including prior developer and productivity tests. Synthetic
snapshots only; no live host network reading, device or native
desktop runtime tested, and no deployment or release.

## Process list availability and memory detail

The actual WIT `system-processes` import returns Result rather
than a bare list. Previously the widget converted any host failure
to an empty vector and showed the same No process data caption for
an observed empty process list, an unsuccessful read, or a nonempty
list with no valid CPU fractions. The pure Result-backed renderer
now shows Process list unavailable for failed reads (without raw
host diagnostics), preserves No process data for an observed empty
list, and distinguishes CPU readings unavailable when all observed
CPU fractions are invalid. Genuine zero CPU is still 0%; Top RAM
independently ranks the same processes even if their CPU is invalid.
The stable top-three ranking and row layout remain unchanged.

The prior RAM process detail divided the u64 memory quantity by
1,073,741,824 and labeled it GB, producing 0.0 GB even for nonzero
small processes. Preserve the existing byte interpretation, display
exact bytes below 1 KiB and independently scale each visible row
through IEC KiB/MiB/GiB/TiB/PiB/EiB above that. Real memory zero
is 0 B, not a missing measurement. No new meter call, process access,
permissions, network, timer, dependency or system command. The
overall RAM used/total meter is unchanged.

Exact parent `ffd6f3ac550c076a8b821311916aa2cd63699891`; prior
meter source blob `da2c5fb0015248460b21da52b5a510ca0e23b48a`,
unchanged WIT blob `1f1e6468894a838aa4e3f4886fa3443cddc21e47`.
Actual native WIT-backed meter tests 8/8 original, pure renderer
seam with new regressions red 8/10 (failed read reported empty;
2 MiB and 64 B both 0.0 GB), candidate 11/11. New tests also cover
all-invalid CPU versus RAM, valid CPU/memory zero, all IEC unit
boundaries and u64 maximum, exact child tree indices. Previous
stable top-three comparison and adaptive network labels retained.

Full locked offline workspace 55/55 native tests and Release
wasm32-unknown-unknown build of all six packages pass, including
all prior developer and productivity tests. Synthetic Result
fixtures only; no actual host process list/device/native desktop
or network read. No measured latency or CPU improvement claimed.
