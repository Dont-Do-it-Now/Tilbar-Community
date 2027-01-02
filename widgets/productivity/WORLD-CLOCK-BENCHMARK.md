# World Clocks render allocation

Each World Clocks label previously formatted three zone times into separate
temporary Strings before formatting the final label. The renderer now writes
the fixed-width ASCII digits into a single pre-sized String. Clock snapshot,
time zone offsets, current Eastern DST rules, labels and output formatting
are unchanged. No timers, refresh rate, host calls or settings are changed.

The real productivity unit test compares the prior formatting path across
20,006 timestamps (six boundaries and 20,000 deterministic full-range u64
values). Existing DST transition, midnight, and calendar tests remain.

Run the standalone synthetic benchmark with the actual production clock
module, without host calls or a Wasm runtime:

```sh
rustc --edition 2024 -O scripts/bench-world-clock.rs -o /tmp/world-clock-bench
/tmp/world-clock-bench
rustc --edition 2024 -O --cfg count_allocations scripts/bench-world-clock.rs -o /tmp/world-clock-alloc
/tmp/world-clock-alloc --verify-allocation
```

Same Linux x86-64 host, Rust 1.101.0, CPU affinity 4, baseline
`9d5785e252ca07262dfb7cd98187422cc7defefd` and candidate, A/B/B/A.
Each run uses 10 warmup batches and 80 timed batches of 20,000 timestamps
(half current-era, half arbitrary u64). Results below are batch-average
nanoseconds per call, not individual request tail latency. Timing is measured
without the allocator wrapper; counts from separate instrumented runs are
shown alongside it.

| Run | Alloc/realloc calls per render | Requested bytes per render | P50/P95/P99 ns |
|---|---:|---:|---:|
| Baseline A1 | 4 | 78 | 427.71 / 595.94 / 889.09 |
| Candidate B1 | 1 | 42 | 93.13 / 96.17 / 106.40 |
| Candidate B2 | 1 | 42 | 92.58 / 107.10 / 365.93 |
| Baseline A2 | 4 | 78 | 557.46 / 822.93 / 1009.68 |

Both runs removed three allocation calls and 36 requested bytes per label;
the baseline failed the allocation guard and the candidate passed it.
Actual locked, offline Rust workspace tests passed 18/18 on baseline plus
the new parity test and candidate alike. These are synthetic native
measurements of the formatting path, not measurements of rendered widgets,
host-process CPU/RAM, Windows/macOS runtime or battery consumption.

`cargo build --locked --offline --release --target wasm32-unknown-unknown
--workspace` also completed successfully for all six widget packages using
the same Rust toolchain and lockfile. The generated Wasm binaries were not
committed or released.
