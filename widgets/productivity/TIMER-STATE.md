# Local timer and stopwatch controls

The live timer, stopwatch and pomodoro use one host-clock snapshot per
render/action and save only user-driven transitions. Start begins timing,
Pause freezes elapsed/remaining time, Resume continues it, Reset clears it.
The stopwatch starts at 00:00, countdowns at their existing duration
(1 minute or 25 minutes); a finished countdown offers an explicit Reset.
The old `running:<timestamp>` value is still understood and the old
`stop` action maps to Pause. No new permission, external service,
notification, background loop or timer duration setting is added. The host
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
