// SPDX-License-Identifier: GPL-3.0-only

//! Offline timer state and presentation. The caller provides one clock
//! snapshot and persists only actual user-driven state transitions.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimerKind {
    Timer,
    Stopwatch,
    Pomodoro,
}

impl TimerKind {
    pub(crate) fn from_widget(widget: &str) -> Self {
        match widget {
            "stopwatch" => Self::Stopwatch,
            "pomodoro" => Self::Pomodoro,
            _ => Self::Timer,
        }
    }

    fn duration(self) -> Option<u64> {
        match self {
            Self::Timer => Some(60),
            Self::Pomodoro => Some(25 * 60),
            Self::Stopwatch => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    Running { started_at: u64, prior_elapsed: u64 },
    Paused { elapsed: u64 },
}

impl State {
    fn decode(saved: &str) -> Self {
        if let Some(body) = saved.strip_prefix("running:") {
            // Backward compatibility: the original format stored only
            // the start timestamp. The optional second field is elapsed
            // time carried across previous pause/resume transitions.
            let (start, elapsed) = body.split_once(':').unwrap_or((body, "0"));
            if let (Ok(started_at), Ok(prior_elapsed)) = (start.parse(), elapsed.parse()) {
                return Self::Running { started_at, prior_elapsed };
            }
        } else if let Some(body) = saved.strip_prefix("paused:")
            && let Ok(elapsed) = body.parse()
        {
            return Self::Paused { elapsed };
        }
        Self::Ready
    }

    fn encode(self) -> String {
        match self {
            Self::Ready => String::new(),
            Self::Running { started_at, prior_elapsed } => format!("running:{started_at}:{prior_elapsed}"),
            Self::Paused { elapsed } => format!("paused:{elapsed}"),
        }
    }

    fn elapsed(self, timestamp: u64) -> u64 {
        match self {
            Self::Ready => 0,
            Self::Running { started_at, prior_elapsed } =>
                prior_elapsed.saturating_add(timestamp.saturating_sub(started_at)),
            Self::Paused { elapsed } => elapsed,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TimerView {
    pub(crate) value: String,
    pub(crate) detail: String,
    pub(crate) primary_label: &'static str,
    pub(crate) primary_action: &'static str,
    pub(crate) show_reset: bool,
}

fn format_duration(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub(crate) fn view(kind: TimerKind, saved: &str, timestamp: u64) -> TimerView {
    let state = State::decode(saved);
    let elapsed = state.elapsed(timestamp);
    let seconds = kind.duration().map_or(elapsed, |duration| duration.saturating_sub(elapsed));
    let value = format_duration(seconds);
    let finished = kind.duration().is_some_and(|duration| elapsed >= duration);
    let detail = if kind == TimerKind::Stopwatch { "elapsed" } else { "remaining" };

    let (detail, primary_label, primary_action, show_reset) = if finished {
        ("Finished".to_owned(), "Reset", "reset", false)
    } else {
        match state {
            State::Ready => ("Ready".to_owned(), "Start", "start", false),
            State::Running { .. } => (format!("{value} {detail}"), "Pause", "pause", true),
            State::Paused { .. } => (format!("Paused · {value} {detail}"), "Resume", "resume", true),
        }
    };

    TimerView { value, detail, primary_label, primary_action, show_reset }
}

/// Return a new persisted value only on a supported state transition.
pub(crate) fn transition(kind: TimerKind, saved: &str, action: &str, timestamp: u64) -> Option<String> {
    let state = State::decode(saved);
    let elapsed = state.elapsed(timestamp);
    let finished = kind.duration().is_some_and(|duration| elapsed >= duration);
    let next = match (action, state) {
        ("reset", _) => State::Ready,
        ("start", State::Ready) => State::Running { started_at: timestamp, prior_elapsed: 0 },
        ("resume" | "start", State::Paused { elapsed }) if !finished =>
            State::Running { started_at: timestamp, prior_elapsed: elapsed },
        // Old guest action names remain accepted while paused time is now
        // retained rather than silently discarded.
        ("pause" | "stop", State::Running { .. }) => State::Paused {
            elapsed: kind.duration().map_or(elapsed, |duration| elapsed.min(duration)),
        },
        _ => return None,
    };
    Some(next.encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopwatch_idle_is_zero_and_pause_resume_keeps_elapsed() {
        let kind = TimerKind::from_widget("stopwatch");
        assert_eq!(kind, TimerKind::Stopwatch);
        assert_eq!(TimerKind::from_widget("pomodoro"), TimerKind::Pomodoro);
        assert_eq!(TimerKind::from_widget("timer"), TimerKind::Timer);
        assert_eq!(view(kind, "", 1000).value, "00:00");
        let running = transition(kind, "", "start", 1000).unwrap();
        assert_eq!(view(kind, &running, 1015).value, "00:15");
        let paused = transition(kind, &running, "pause", 1015).unwrap();
        assert_eq!(view(kind, &paused, 2000).value, "00:15");
        assert_eq!(view(kind, &paused, 2000).primary_label, "Resume");
        let resumed = transition(kind, &paused, "resume", 2000).unwrap();
        assert_eq!(view(kind, &resumed, 2007).value, "00:22");
        assert_eq!(transition(kind, &resumed, "reset", 2007).unwrap(), "");
    }

    #[test]
    fn countdown_pauses_and_resumes_without_counting_paused_time() {
        let kind = TimerKind::Timer;
        assert_eq!(view(kind, "", 1000).value, "01:00");
        let running = transition(kind, "", "start", 1000).unwrap();
        assert_eq!(view(kind, &running, 1010).value, "00:50");
        let paused = transition(kind, &running, "pause", 1010).unwrap();
        assert_eq!(view(kind, &paused, 1090).value, "00:50");
        let resumed = transition(kind, &paused, "resume", 1100).unwrap();
        assert_eq!(view(kind, &resumed, 1115).value, "00:35");
        assert_eq!(view(kind, &resumed, 1150).value, "00:00");
        assert_eq!(view(kind, &resumed, 1150).primary_label, "Reset");
        assert!(!view(kind, &resumed, 1150).show_reset);
    }

    #[test]
    fn pomodoro_legacy_state_and_stale_actions_are_safe() {
        let kind = TimerKind::Pomodoro;
        let old = "running:1000";
        assert_eq!(view(kind, old, 1030).value, "24:30");
        assert_eq!(transition(kind, old, "start", 1030), None);
        let paused = transition(kind, old, "stop", 1030).unwrap();
        assert_eq!(view(kind, &paused, 4000).value, "24:30");
        let completed = transition(kind, old, "pause", 9999).unwrap();
        assert_eq!(view(kind, &completed, 10000).detail, "Finished");
        assert_eq!(transition(kind, &completed, "resume", 10000), None);
        assert_eq!(transition(kind, &completed, "reset", 10000).unwrap(), "");
    }

    #[test]
    fn invalid_state_and_reversed_clock_do_not_overflow() {
        for saved in ["invalid", "running:bad", "running:1:2:3", "paused:-1"] {
            assert_eq!(view(TimerKind::Stopwatch, saved, 42).value, "00:00");
        }
        assert_eq!(view(TimerKind::Timer, "running:100:10", 90).value, "00:50");
        assert_eq!(view(TimerKind::Timer, "running:0:18446744073709551615", u64::MAX).value, "00:00");
    }
}
