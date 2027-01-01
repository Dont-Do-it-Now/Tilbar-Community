// SPDX-License-Identifier: GPL-3.0-only

//! Live productivity widgets. Clock values come from the host clock; timers,
//! notes and todos use the extension state store rather than placeholder data.

wit_bindgen::generate!({
    world: "extension",
    path: "../../sdk/wit",
});

const MINUTE: u64 = 60;

fn text(value: impl Into<String>) -> Node {
    Node { kind: NodeKind::Text(value.into()), children: Vec::new() }
}

fn icon(glyph: &str) -> Node {
    Node { kind: NodeKind::Icon(glyph.to_owned()), children: Vec::new() }
}

fn icon_for(widget: &str) -> &'static str {
    match widget {
        "now-playing" | "now-playing-bar" => "\u{ec4f}",
        "apps" | "recently-opened" => "\u{e737}",
        "todos" | "notes" => "\u{ec4f}",
        "timer" | "stopwatch" | "pomodoro" => "\u{e8a9}",
        _ => "\u{e8a9}",
    }
}

fn caption(value: impl Into<String>) -> Node {
    Node { kind: NodeKind::Caption(value.into()), children: Vec::new() }
}

fn row(children: Vec<u32>) -> Node {
    Node { kind: NodeKind::Row, children }
}

fn column(children: Vec<u32>) -> Node {
    Node { kind: NodeKind::Column, children }
}

fn spacer() -> Node {
    Node { kind: NodeKind::Spacer, children: Vec::new() }
}

fn progress(value: f32) -> Node {
    Node { kind: NodeKind::Progress(value.clamp(0., 1.)), children: Vec::new() }
}

fn button(label: &str, action: &str) -> Node {
    Node {
        kind: NodeKind::Button(Button { label: label.to_owned(), action: action.to_owned() }),
        children: Vec::new(),
    }
}

fn input(id: &str, placeholder: &str, value: String) -> Node {
    Node {
        kind: NodeKind::TextInput(TextInput {
            id: id.to_owned(),
            placeholder: placeholder.to_owned(),
            value,
        }),
        children: Vec::new(),
    }
}

mod clock;

fn clock(widget: &str) -> Vec<Node> {
    let timestamp = now();
    let (hours, minutes, seconds) = clock::parts(timestamp);
    let value = match widget {
        "calendar" => clock::date(timestamp),
        "flip-clock" => format!("{hours:02}:{minutes:02}:{seconds:02}"),
        "analog-minimal" => format!("{hours:02}:{minutes:02}"),
        "hourly" => format!("{hours:02}:{minutes:02}"),
        "world-clocks" => clock::world_summary(timestamp),
        _ => format!("{hours:02}:{minutes:02}"),
    };
    let minute_progress = (minutes * 60 + seconds) as f32 / 3600.;
    vec![
        column(vec![1]),
        row(vec![2, 3, 4, 5, 6]),
        icon(icon_for(widget)),
        text(match widget {
            "calendar" => "Calendar",
            "analog-minimal" => "Analog Minimal",
            "hourly" => "Hourly",
            "world-clocks" => "World Clocks",
            _ => "Flip Clock",
        }),
        spacer(),
        text(value),
        progress(minute_progress),
    ]
}

fn state_number(prefix: &str) -> Option<u64> {
    load_state()
        .strip_prefix(prefix)
        .and_then(|value| value.parse().ok())
}

fn timer(widget: &str) -> Vec<Node> {
    let duration = if widget == "pomodoro" { 25 * MINUTE } else { 60 };
    let started = state_number("running:");
    let (value, detail, action) = match started {
        Some(start) => {
            let elapsed = now().saturating_sub(start);
            if widget == "stopwatch" {
                (elapsed, format!("{:02}:{:02} elapsed", elapsed / 60, elapsed % 60), "stop")
            } else {
            let remaining = duration.saturating_sub(elapsed);
            let action = if remaining == 0 { "reset" } else { "stop" };
            (remaining, format!("{:02}:{:02} remaining", remaining / 60, remaining % 60), action)
            }
        }
        None => (duration, "Ready".to_owned(), "start"),
    };
    vec![
        column(vec![1, 6, 7]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(widget)),
        text(match widget { "pomodoro" => "Pomodoro", "stopwatch" => "Stopwatch", _ => "Timer" }),
        spacer(),
        text(format!("{:02}:{:02}", value / 60, value % 60)),
        caption(detail),
        button(if action == "start" { "Start" } else { "Stop" }, action),
    ]
}

fn text_state(widget: &str) -> Vec<Node> {
    let saved = load_state();
    let value = if saved.is_empty() { "".to_owned() } else { saved };
    vec![
        column(vec![1, 6, 7]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(widget)),
        text(if widget == "todos" { "Todos" } else { "Notes" }),
        spacer(),
        input("content", if widget == "todos" { "Add a todo" } else { "Write a note" }, value.clone()),
        caption(if value.is_empty() { "No saved content" } else { "Saved locally" }),
        button("Clear", "clear"),
    ]
}

fn now_playing(compact: bool) -> Vec<Node> {
    let media = media_now().ok().flatten();
    let (title, detail, action) = match media {
        Some(media) => {
            let detail = if media.artist.is_empty() {
                media.app.clone()
            } else {
                format!("{} · {}", media.artist, media.app)
            };
            let action = if media.playing { "pause" } else { "play" };
            (media.title, detail, action)
        }
        None => ("No media playing".to_owned(), "Windows media session unavailable".to_owned(), "play"),
    };
    vec![
        column(vec![1, 6, 7]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(if compact { "now-playing-bar" } else { "now-playing" })),
        text(if compact { "Now Playing Bar" } else { "Now Playing" }),
        spacer(),
        text(title),
        caption(detail),
        button(if action == "pause" { "Pause" } else { "Play" }, action),
    ]
}

fn window_list(compact: bool) -> Vec<Node> {
    let titles = windows()
        .ok()
        .unwrap_or_default()
        .into_iter()
        .filter(|window| !window.title.is_empty())
        .take(3)
        .map(|window| window.title)
        .collect::<Vec<_>>();
    let detail = if titles.is_empty() {
        "No visible windows".to_owned()
    } else {
        titles.join(" · ")
    };
    vec![
        column(vec![1]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(if compact { "recently-opened" } else { "apps" })),
        text(if compact { "Recently Opened" } else { "Apps" }),
        spacer(),
        caption(detail),
    ]
}

struct Productivity;

impl Guest for Productivity {
    fn render(widget: String) -> Vec<Node> {
        let name = widget.rsplit('.').next().unwrap_or(widget.as_str());
        match name {
            "timer" | "stopwatch" | "pomodoro" => timer(name),
            "todos" | "notes" => text_state(name),
            "now-playing" => now_playing(false),
            "now-playing-bar" => now_playing(true),
            "apps" => window_list(false),
            "recently-opened" => window_list(true),
            _ => clock(name),
        }
    }

    fn activate(widget: String, action: String) {
        let name = widget.rsplit('.').next().unwrap_or(widget.as_str());
        if matches!(name, "timer" | "stopwatch" | "pomodoro") {
            match action.as_str() {
                "start" => { let _ = save_state(&format!("running:{}", now())); }
                "stop" | "reset" => { let _ = save_state(""); }
                _ => {}
            }
        } else if matches!(name, "todos" | "notes") {
            if action == "clear" { let _ = save_state(""); }
            if let Some(value) = action.strip_prefix("input-changed:content:") {
                let _ = save_state(value);
            }
        } else if matches!(name, "now-playing" | "now-playing-bar") {
            let command = match action.as_str() {
                "play" => MediaCommand::Play,
                "pause" => MediaCommand::Pause,
                _ => return,
            };
            let _ = media_control(command);
        }
    }

    fn fetched(_: u32, _: Result<Response, String>) {}
    fn settings_changed() {}
    fn answer(_: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_: String) {}
    fn shortcut(_: String) {}
}

export!(Productivity);
