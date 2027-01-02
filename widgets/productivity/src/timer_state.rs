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

    pub(crate) fn setting_key(self) -> Option<&'static str> {
        match self {
            Self::Timer => Some("timer_seconds"),
            Self::Pomodoro => Some("pomodoro_minutes"),
            Self::Stopwatch => None,
        }
    }

    fn duration(self, setting: Option<&str>) -> Option<u64> {
        let (default, maximum, factor) = match self {
            Self::Timer => (60, 86_400, 1),
            Self::Pomodoro => (25, 180, 60),
            Self::Stopwatch => return None,
        };
        // Numeric settings may arrive as integral decimal strings. Reject
        // nonfinite, fractional and out-of-range values instead of silently
        // truncating or overflowing the persisted elapsed-time calculation.
        let value = setting.and_then(|raw| {
            let raw = raw.trim();
            let whole = match raw.split_once('.') {
                Some((whole, fraction))
                    if !fraction.is_empty() && fraction.bytes().all(|digit| digit == b'0') => whole,
                Some(_) => return None,
                None => raw,
            };
            whole.parse::<u64>().ok()
        }).filter(|value| (1..=maximum).contains(value)).unwrap_or(default);
        Some(value * factor)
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

pub(crate) fn view_configured(kind: TimerKind, saved: &str, timestamp: u64, setting: Option<&str>) -> TimerView {
    let state = State::decode(saved);
    let elapsed = state.elapsed(timestamp);
    let duration = kind.duration(setting);
    let seconds = duration.map_or(elapsed, |duration| duration.saturating_sub(elapsed));
    let value = format_duration(seconds);
    let finished = duration.is_some_and(|duration| elapsed >= duration);
    let detail = if kind == TimerKind::Stopwatch { "elapsed" } else { "remaining" };

    let (detail, primary_label, primary_action, show_reset) = if finished {
        ("Finished".to_owned(), "Restart", "restart", true)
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
pub(crate) fn transition_configured(kind: TimerKind, saved: &str, action: &str, timestamp: u64, setting: Option<&str>) -> Option<String> {
    let state = State::decode(saved);
    let elapsed = state.elapsed(timestamp);
    let duration = kind.duration(setting);
    let finished = duration.is_some_and(|duration| elapsed >= duration);
    let next = match (action, state) {
        ("reset", _) => State::Ready,
        // Revalidate completion at activation time. A duplicate click or
        // a duration change that makes the old session unfinished must not
        // restart a currently active countdown.
        ("restart", _) if finished => State::Running { started_at: timestamp, prior_elapsed: 0 },
        ("start", State::Ready) => State::Running { started_at: timestamp, prior_elapsed: 0 },
        ("resume" | "start", State::Paused { elapsed }) if !finished =>
            State::Running { started_at: timestamp, prior_elapsed: elapsed },
        // Old guest action names remain accepted while paused time is now
        // retained rather than silently discarded.
        ("pause" | "stop", State::Running { .. }) => State::Paused {
            elapsed: duration.map_or(elapsed, |duration| elapsed.min(duration)),
        },
        _ => return None,
    };
    Some(next.encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(kind: TimerKind, saved: &str, timestamp: u64) -> TimerView {
        view_configured(kind, saved, timestamp, None)
    }

    fn transition(kind: TimerKind, saved: &str, action: &str, timestamp: u64) -> Option<String> {
        transition_configured(kind, saved, action, timestamp, None)
    }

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
        assert_eq!(view(kind, &resumed, 1150).primary_label, "Restart");
        assert!(view(kind, &resumed, 1150).show_reset);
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
    fn completed_countdowns_restart_once_with_current_duration() {
        for (kind, setting, duration) in [
            (TimerKind::Timer, Some("300"), 300),
            (TimerKind::Pomodoro, Some("45"), 2700),
        ] {
            let now = 10_000;
            for old in [format!("running:{}", now-duration), format!("paused:{duration}")] {
                let done = view_configured(kind, &old, now, setting);
                assert_eq!((done.detail.as_str(), done.primary_label, done.primary_action, done.show_reset),
                    ("Finished", "Restart", "restart", true));
                let next = transition_configured(kind, &old, "restart", now, setting).unwrap();
                assert_eq!(next, "running:10000:0");
                assert_eq!(view_configured(kind, &next, now, setting).value, format_duration(duration));
                assert_eq!(view_configured(kind, &next, now+1, setting).value, format_duration(duration-1));
                assert_eq!(transition_configured(kind, &next, "restart", now+1, setting), None);
                assert_eq!(transition_configured(kind, &old, "reset", now, setting), Some(String::new()));
            }
        }
    }

    #[test]
    fn restart_rejects_stale_non_finished_and_stopwatch_actions() {
        for (kind, saved, setting) in [
            (TimerKind::Timer, "", Some("60")),
            (TimerKind::Timer, "running:100", Some("60")),
            (TimerKind::Timer, "paused:10", Some("60")),
            (TimerKind::Timer, "paused:90", Some("120")),
            (TimerKind::Stopwatch, "running:0", None),
            (TimerKind::Stopwatch, "paused:999", None),
        ] {
            assert_eq!(transition_configured(kind, saved, "restart", 110, setting), None);
        }
    }

    #[test]
    fn invalid_state_and_reversed_clock_do_not_overflow() {
        for saved in ["invalid", "running:bad", "running:1:2:3", "paused:-1"] {
            assert_eq!(view(TimerKind::Stopwatch, saved, 42).value, "00:00");
        }
        assert_eq!(view(TimerKind::Timer, "running:100:10", 90).value, "00:50");
        assert_eq!(view(TimerKind::Timer, "running:0:18446744073709551615", u64::MAX).value, "00:00");
    }
    #[test]
    fn configurable_durations_are_bounded_and_defaults_preserved() {
        let timer = TimerKind::Timer;
        let pomodoro = TimerKind::Pomodoro;
        assert_eq!(timer.setting_key(), Some("timer_seconds"));
        assert_eq!(pomodoro.setting_key(), Some("pomodoro_minutes"));
        assert_eq!(TimerKind::Stopwatch.setting_key(), None);
        assert_eq!(view_configured(timer, "", 100, Some("300")).value, "05:00");
        assert_eq!(view_configured(pomodoro, "", 100, Some("45.0")).value, "45:00");
        assert_eq!(view_configured(timer, "", 100, Some("86400")).value, "1440:00");
        for invalid in [None, Some(""), Some("NaN"), Some("inf"), Some("0"), Some("-1"), Some("1.5"), Some("300.000000000000001"), Some("300."), Some("86401"), Some("1e100")] {
            assert_eq!(view_configured(timer, "", 100, invalid).value, "01:00");
        }
        assert_eq!(view_configured(pomodoro, "", 100, Some("181")).value, "25:00");
        assert_eq!(view_configured(TimerKind::Stopwatch, "", 100, Some("300")).value, "00:00");
    }

    #[test]
    fn configured_duration_drives_view_and_actions_with_legacy_state() {
        let kind = TimerKind::Timer;
        let setting = Some("300");
        let started = transition_configured(kind, "", "start", 100, setting).unwrap();
        assert_eq!(started, "running:100:0");
        assert_eq!(view_configured(kind, &started, 160, setting).value, "04:00");
        let paused = transition_configured(kind, &started, "pause", 190, setting).unwrap();
        assert_eq!(paused, "paused:90");
        assert_eq!(view_configured(kind, &paused, 900, setting).value, "03:30");
        let resumed = transition_configured(kind, &paused, "resume", 900, setting).unwrap();
        assert_eq!(view_configured(kind, &resumed, 1110, setting).detail, "Finished");
        // Legacy state and a live setting change retain elapsed seconds.
        assert_eq!(view_configured(kind, "running:100", 160, Some("120")).value, "01:00");
        assert_eq!(view_configured(kind, "paused:90", 900, Some("60")).detail, "Finished");
        assert_eq!(transition_configured(kind, "paused:90", "resume", 900, Some("60")), None);
        assert!(transition_configured(kind, "paused:90", "resume", 900, Some("120")).is_some());
    }

}
