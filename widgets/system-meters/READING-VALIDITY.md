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
  without hiding the other measured direction. Valid zero and rate
  formatting are unchanged.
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
