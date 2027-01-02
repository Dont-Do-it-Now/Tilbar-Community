// SPDX-License-Identifier: GPL-3.0-only

//! Run from the repository root:
//! rustc --edition 2024 -O scripts/bench-world-clock.rs -o /tmp/world-clock-bench
//! /tmp/world-clock-bench
//! For independent allocation measurement, compile with --cfg count_allocations
//! and run with --verify-allocation. Timing is best measured without counters.
#[allow(dead_code)]
#[path = "../widgets/productivity/src/clock.rs"]
mod clock;

use std::{hint::black_box, time::Instant};

#[cfg(count_allocations)]
mod allocations {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        sync::atomic::{AtomicU64, Ordering::Relaxed},
    };
    struct Counted;
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);

    // SAFETY: all allocation operations are delegated unchanged to System;
    // the relaxed atomic counters do not allocate.
    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size() as u64, Relaxed);
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size as u64, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counted = Counted;

    pub fn snapshot() -> (u64, u64) {
        (CALLS.load(Relaxed), BYTES.load(Relaxed))
    }
}

fn main() {
    const BATCH: usize = 20_000;
    const RUNS: usize = 80;
    let mut ts = Vec::with_capacity(BATCH);
    let mut seed = 0x2045_ba85_9627_9e16u64;
    for i in 0..BATCH {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        // Mix current-era, midnight crossings and arbitrary u64 timestamps.
        ts.push(if i % 2 == 0 {
            1_600_000_000 + seed % 400_000_000
        } else {
            seed
        });
    }
    let expected: Vec<_> = ts.iter().map(|&t| clock::world_summary(t)).collect();
    let scan = || {
        for &t in &ts {
            black_box(clock::world_summary(black_box(t)));
        }
    };
    for _ in 0..10 {
        scan();
    }
    let mut samples = [0.0; RUNS];
    #[cfg(count_allocations)]
    let before = allocations::snapshot();
    for sample in &mut samples {
        let start = Instant::now();
        scan();
        *sample = start.elapsed().as_nanos() as f64 / BATCH as f64;
    }
    #[cfg(count_allocations)]
    let after = allocations::snapshot();
    // Equality checks outside the measured loop.
    for (&t, value) in ts.iter().zip(expected) {
        assert_eq!(clock::world_summary(t), value);
    }
    samples.sort_by(f64::total_cmp);
    println!("P50/P95/P99 = {:.2}/{:.2}/{:.2} ns/call", samples[39], samples[75], samples[79]);
    let verify = std::env::args().any(|arg| arg == "--verify-allocation");
    #[cfg(count_allocations)]
    {
        let n = (BATCH * RUNS) as f64;
        let calls = (after.0 - before.0) as f64 / n;
        let bytes = (after.1 - before.1) as f64 / n;
        println!("{calls:.4} allocation calls, {bytes:.2} allocated bytes/call");
        if verify {
            assert!(calls <= 1.0, "one String allocation expected per world clock summary");
        }
    }
    #[cfg(not(count_allocations))]
    assert!(!verify, "compile with --cfg count_allocations to check allocation counts");
}
