# Local timer and stopwatch controls

The live timer, stopwatch and pomodoro use one host-clock snapshot per
render/action and save only user-driven transitions. Start begins timing,
Pause freezes elapsed/remaining time, Resume continues it, Reset clears it.
The stopwatch starts at 00:00, countdowns at their configured duration
(1 minute or 25 minutes by default); a finished countdown offers Restart and an explicit Reset.
The old `running:<timestamp>` value is still understood and the old
`stop` action maps to Pause. No new permission, external service,
notification or background loop is added. The host
continues to own storage lifetime and scope; state is not read from actual
desktop instances in the tests.

UX comparison (design only, no code copied): GNOME Clocks
[stopwatch-face.vala](https://github.com/GNOME/gnome-clocks/blob/25732ce1a3f2bbbd37d92c32f0a87a9400848142/src/stopwatch-face.vala)
and
[timer-item.vala](https://github.com/GNOME/gnome-clocks/blob/25732ce1a3f2bbbd37d92c32f0a87a9400848142/src/timer-item.vala),
pinned commit `25732ce1a3f2bbbd37d92c32f0a87a9400848142` (repo updated 2026-12-28).
The source notices permit GPL version 2 or later; its
[license](https://github.com/GNOME/gnome-clocks/blob/25732ce1a3f2bbbd37d92c32f0a87a9400848142/LICENSE.md)
contains GPL-2.0 text. Their established Pause/Resume/Reset interaction is
used as a behavioral reference only. Tilbar's existing GPL-3.0-only license
is unchanged.

Run the pure state tests independently of Wasm bindings:

    rustc --edition=2024 --test widgets/productivity/src/timer_state.rs -o timer-state-tests
    ./timer-state-tests

Rust 1.101.0 synthetic fixtures cover elapsed and remaining time, pause
and resume, reset, finished countdown, original state migration,
malformed state and a reversed clock. Extracted exact old renderer/action
branches reproduced stopwatch 01:00 idle and zeroed stopped elapsed (0/2);
the new state module and actual renderer/action wired to inert synthetic
host functions passed 6/6. Full offline Cargo tests require the existing
`wit-bindgen-rust-macro` dependency, absent from the local cache.
No live desktop, account, network, media, published widget or native guest
runtime was used or validated.


## Duration settings

The existing Tilbar extension settings can now configure countdowns:

```toml
[extension.productivity]
timer_seconds = 300
pomodoro_minutes = 45
```

The Timer setting accepts 1–86,400 whole seconds (default 60); the
Pomodoro setting accepts 1–180 whole minutes (default 25). Integral
decimal numeric strings such as `45.0` are also accepted; fractional,
missing, zero, nonfinite, malformed or out-of-range inputs use the
original default. Stopwatch never reads a duration setting. The widget
still displays total minutes and seconds (e.g. 90:00 for 90 minutes).

Both rendering and user actions read the same validated duration.
A setting change applies to the elapsed seconds of the existing
session; it does not reset the session or rewrite persisted state.
A lower duration can therefore finish a running/paused countdown; Reset
returns to Ready and Restart immediately starts the next countdown with
the configured duration. Existing
`running:<timestamp>`, `running:<timestamp>:<prior_elapsed>` and
`paused:<elapsed>` records stay compatible.

Behavioral comparator: the same pinned GNOME Clocks commit and license
above, actual `timer-item.vala` blob
`372ebccc5b9e4f6b53a4a2edbe7a7c39699af65a` defines user duration from
hours/minutes/seconds, and
[`timer-face.vala`](https://github.com/GNOME/gnome-clocks/blob/25732ce1a3f2bbbd37d92c32f0a87a9400848142/src/timer-face.vala)
blob `0f44d10d09f279b2015d295066723a21b807de82` uses a duration-changed
callback. This is independent implementation using Tilbar's existing
setting ABI; no comparator code was copied.

Verification on Rust 1.101.0, exact published source
`1490d2759783f9996ee560eea22be161551eef55` as baseline:
- Actual native productivity tests 16/16 baseline → 19/19 candidate.
- Standalone timer module 6/6 including custom/legacy state, duration
  bounds, invalid input and live duration changes.
- A deliberately overprecise fractional value `300.000000000000001`
  failed with the initial floating parser (unexpected 05:00); exact
  decimal-integer parsing fixes it. Both TOML manifests parse, and
  generated WIT-backed node tests cover configured labels and actions.
- Actual locked offline Release `wasm32-unknown-unknown` build passes
  with the existing WIT dependency. No new network/system permissions,
  runtime dependency, state format, or refresh timer. No live Tilbar
  desktop, settings dialog, host storage, media operation or deployment
  was exercised. No measured runtime CPU/performance improvement claimed.

```sh
cargo test -p tilbar-community-productivity --locked --offline
cargo build -p tilbar-community-productivity --target wasm32-unknown-unknown --release --locked --offline
```


## Repeat a finished countdown

After a Timer or Pomodoro completes, Restart starts a fresh countdown
immediately at the current configured duration, and Reset remains
available to return to Ready without starting. Previously repeating
required Reset then Start (two actions and two state writes); the new
path needs one action and one state write. Restart is only accepted
while the current countdown is finished. A double-click, an expired
button action after Reset, a longer duration setting or a reversed clock
that makes the countdown unfinished will not restart an active session.
Stopwatch retains all previous behavior. No additional timer, polling,
state format, permission, or host call per render/action is introduced.

Behavioral comparison: the pinned GNOME Clocks `timer-item.vala`
above (GPL-2.0-or-later, blob `372ebccc5b9e4f6b53a4a2edbe7a7c39699af65a`)
automatically returns a completed countdown to STOPPED with its
original duration, ready for another start. Tilbar retains its explicit
Finished state and adds the equivalent convenient repeat action,
implemented independently using its own transition model.

Verification against exact parent
`b73f865d3aa75348539899c89816188e5c4749d9` (Rust 1.101.0):
- Unchanged native WIT-backed productivity suite 23/23.
- New/updated regression assertions 22/25 on baseline, failing
  finished-state label and actual node/action expectations; 25/25 with
  the implementation, including the previous media progress and
  unavailable-session regressions.
- Synthetic custom Timer/Pomodoro fixtures cover exact expiry, running
  and paused persisted state, fresh timestamp, full duration, next
  second, double-click rejection, Reset, stale action after duration
  change, and Stopwatch rejection.
- Actual locked offline Release Wasm build passes. No native Tilbar
  desktop/storage/media session or device used. The action/write count
  follows the pure transition and existing save-state path; it is not
  a measured native latency or CPU improvement.
