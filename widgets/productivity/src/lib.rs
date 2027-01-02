// SPDX-License-Identifier: GPL-3.0-only

//! Live productivity widgets. Clock values come from the host clock; timers,
//! notes and todos use the extension state store rather than placeholder data.

wit_bindgen::generate!({
    world: "extension",
    path: "../../sdk/wit",
});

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

mod timer_state;

fn timer(widget: &str) -> Vec<Node> {
    let kind = timer_state::TimerKind::from_widget(widget);
    let configured = kind.setting_key().and_then(setting);
    timer_nodes(widget, timer_state::view_configured(kind, &load_state(), now(), configured.as_deref()))
}

fn timer_nodes(widget: &str, view: timer_state::TimerView) -> Vec<Node> {
    let mut nodes = vec![
        column(vec![1, 6, 7]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(widget)),
        text(match widget { "pomodoro" => "Pomodoro", "stopwatch" => "Stopwatch", _ => "Timer" }),
        spacer(),
        text(view.value),
        caption(view.detail),
        row(if view.show_reset { vec![8, 9] } else { vec![8] }),
        button(view.primary_label, view.primary_action),
    ];
    if view.show_reset {
        nodes.push(button("Reset", "reset"));
    }
    nodes
}

fn text_state(widget: &str) -> Vec<Node> {
    text_state_nodes(widget, load_state())
}

fn text_state_nodes(widget: &str, saved: String) -> Vec<Node> {
    // The input owns this text. Inspect its emptiness before moving it,
    // instead of cloning up to 64 KiB of saved note state per render.
    let has_content = !saved.is_empty();
    let value = if has_content { saved } else { String::new() };
    vec![
        column(vec![1, 6, 7]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(widget)),
        text(if widget == "todos" { "Todos" } else { "Notes" }),
        spacer(),
        input("content", if widget == "todos" { "Add a todo" } else { "Write a note" }, value),
        caption(if has_content { "Saved locally" } else { "No saved content" }),
        button("Clear", "clear"),
    ]
}

fn now_playing(compact: bool) -> Vec<Node> {
    now_playing_result_nodes(compact, media_now())
}

fn now_playing_result_nodes(compact: bool, observed: Result<Option<Media>, String>) -> Vec<Node> {
    match observed {
        Ok(media) => now_playing_nodes(compact, media),
        // Do not conflate an unsuccessful read with an empty player list,
        // or expose provider error text in a persistent desktop widget.
        Err(_) => unavailable_media_nodes(compact, true),
    }
}

// Host positions are seconds. Unknown length is not zero progress, and
// a stale overrun after a track change must not exceed the displayed total.
fn media_progress(position: MediaPosition) -> Option<(f32, String)> {
    let total = position.length;
    if total == 0 {
        return None;
    }
    let elapsed = position.elapsed.min(total);
    let value = (f64::from(elapsed) / f64::from(total)) as f32;
    let label = if total >= 3600 {
        format!("{:01}:{:02}:{:02} / {:01}:{:02}:{:02}",
            elapsed / 3600, elapsed / 60 % 60, elapsed % 60,
            total / 3600, total / 60 % 60, total % 60)
    } else {
        format!("{:02}:{:02} / {:02}:{:02}",
            elapsed / 60, elapsed % 60, total / 60, total % 60)
    };
    Some((value, label))
}

fn unavailable_media_nodes(compact: bool, failed: bool) -> Vec<Node> {
    // Deliberately separate the no-player layout from the active layout.
    // There is no player here to receive a Play/Pause action.
    vec![
        column(vec![1, 6]),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(if compact { "now-playing-bar" } else { "now-playing" })),
        text(if compact { "Now Playing Bar" } else { "Now Playing" }),
        spacer(),
        text(if failed { "Media session unavailable" } else { "No media playing" }),
        caption(if failed { "Playback information unavailable" } else { "No active media session" }),
    ]
}

fn now_playing_nodes(compact: bool, media: Option<Media>) -> Vec<Node> {
    let Some(media) = media else {
        return unavailable_media_nodes(compact, false);
    };
    let detail = if media.artist.is_empty() {
        media.app
    } else {
        format!("{} · {}", media.artist, media.app)
    };
    let action = if media.playing { "pause" } else { "play" };
    let position = media.position.and_then(media_progress);
    let mut nodes = Vec::with_capacity(if position.is_some() { 11 } else { 8 });
    nodes.extend([
        column(if position.is_some() { vec![1, 6, 7, 8] } else { vec![1, 6, 7] }),
        row(vec![2, 3, 4, 5]),
        icon(icon_for(if compact { "now-playing-bar" } else { "now-playing" })),
        text(if compact { "Now Playing Bar" } else { "Now Playing" }),
        spacer(),
        text(media.title),
        caption(detail),
    ]);
    if let Some((value, label)) = position {
        // Read-only progress: WIT exposes no seek command. Use the existing
        // button action and leave the host's reported position authoritative.
        nodes.extend([progress(value), row(vec![9, 10]), caption(label)]);
    }
    nodes.push(button(if action == "pause" { "Pause" } else { "Play" }, action));
    nodes
}

fn window_list(compact: bool) -> Vec<Node> {
    window_list_nodes(compact, windows())
}

fn window_list_nodes(compact: bool, observed: Result<Vec<WindowInfo>, String>) -> Vec<Node> {
    let detail = match observed {
        Err(_) => "Window list unavailable".to_owned(),
        Ok(windows) => {
            let mut titles = windows.into_iter()
                .filter(|window| !window.title.is_empty())
                .take(3)
                .map(|window| window.title)
                .collect::<Vec<_>>();
            // The list owns these strings already. A single title needs
            // neither a join nor a copy; keep multi-title joining unchanged.
            match titles.len() {
                0 => "No visible windows".to_owned(),
                1 => titles.pop().unwrap(),
                _ => titles.join(" · "),
            }
        }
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
            let kind = timer_state::TimerKind::from_widget(name);
            let configured = kind.setting_key().and_then(setting);
            if let Some(state) = timer_state::transition_configured(kind, &load_state(), &action, now(), configured.as_deref()) {
                let _ = save_state(&state);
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

#[cfg(test)]
mod render_tests {
    use super::*;

    fn fixture_window(title: String) -> WindowInfo {
        WindowInfo { id: 0, title, app: "fixture app".into(), display: 0,
            workspace: None, minimized: false, focused: false }
    }

    fn window_caption(nodes: &[Node]) -> &str {
        match &nodes[5].kind { NodeKind::Caption(value) => value, _ => panic!("window caption") }
    }

    #[test]
    fn unavailable_window_list_is_not_reported_as_empty() {
        for compact in [false, true] {
            let empty = window_list_nodes(compact, Ok(vec![]));
            assert_eq!(window_caption(&empty), "No visible windows");
            let failed = window_list_nodes(compact, Err("synthetic-private-diagnostic".into()));
            assert_eq!(window_caption(&failed), "Window list unavailable");
        }
    }

    #[test]
    fn window_list_preserves_first_three_nonempty_titles_and_variant() {
        for compact in [false, true] {
            let windows = ["", "한글", " ", "", "🙂·fixture", "ignored"].into_iter()
                .map(|title| fixture_window(title.into())).collect();
            let nodes = window_list_nodes(compact, Ok(windows));
            assert_eq!(window_caption(&nodes), "한글 ·   · 🙂·fixture");
            assert!(matches!(&nodes[3].kind, NodeKind::Text(title)
                if title == if compact {"Recently Opened"} else {"Apps"}));
            let two = window_list_nodes(compact, Ok(vec![fixture_window("one".into()), fixture_window("two".into())]));
            assert_eq!(window_caption(&two), "one · two");
            let blanks = window_list_nodes(compact, Ok(vec![fixture_window(String::new())]));
            assert_eq!(window_caption(&blanks), "No visible windows");
        }
    }

    #[test]
    fn single_window_title_moves_directly_to_caption() {
        let title = "Synthetic 한글 🙂".repeat(2048);
        let original = title.as_ptr();
        let length = title.len();
        let nodes = window_list_nodes(false, Ok(vec![fixture_window(title)]));
        let actual = window_caption(&nodes);
        assert_eq!(actual.len(), length);
        assert_eq!(actual.as_ptr(), original, "owned title was unnecessarily copied");
    }

    #[test]
    fn note_and_todo_preserve_exact_text_placeholder_caption_and_actions() {
        for (widget, title, placeholder) in [("notes", "Notes", "Write a note"), ("todos", "Todos", "Add a todo")] {
            for saved in ["", " ", "한글 🐈‍⬛\nTODO: synthetic"] {
                let nodes = text_state_nodes(widget, saved.to_owned());
                assert!(matches!(&nodes[3].kind, NodeKind::Text(value) if value == title));
                assert!(matches!(&nodes[5].kind, NodeKind::TextInput(input)
                    if input.id == "content" && input.placeholder == placeholder && input.value == saved));
                assert!(matches!(&nodes[6].kind, NodeKind::Caption(value)
                    if value == if saved.is_empty() {"No saved content"} else {"Saved locally"}));
                assert!(matches!(&nodes[7].kind, NodeKind::Button(button)
                    if button.label == "Clear" && button.action == "clear"));
            }
        }
    }

    #[test]
    fn saved_note_buffer_is_transferred_to_input_without_a_full_copy() {
        for widget in ["notes", "todos"] {
            // The WIT save-state contract permits up to 64 KiB.
            for saved in ["한글 synthetic\n".repeat(2048), "a".repeat(65_536)] {
                let source = saved.as_ptr();
                let length = saved.len();
                let nodes = text_state_nodes(widget, saved);
                let NodeKind::TextInput(input) = &nodes[5].kind else { panic!("text input") };
                assert_eq!(input.value.len(), length);
                assert_eq!(input.value.as_ptr(), source, "saved buffer was cloned");
            }
        }
    }

    fn media(artist: &str, playing: bool) -> Media {
        Media { title: "Synthetic track".into(), artist: artist.into(), app: "Synthetic player".into(),
            playing, position: None }
    }

    #[test]
    fn now_playing_preserves_display_and_actions_for_available_media() {
        for compact in [false, true] {
            for (artist, playing, detail, action, label) in [
                ("", false, "Synthetic player", "play", "Play"),
                ("Artist", true, "Artist · Synthetic player", "pause", "Pause"),
            ] {
                let nodes = now_playing_nodes(compact, Some(media(artist, playing)));
                assert!(matches!(&nodes[5].kind, NodeKind::Text(value) if value == "Synthetic track"));
                assert!(matches!(&nodes[6].kind, NodeKind::Caption(value) if value == detail));
                assert!(matches!(&nodes[7].kind, NodeKind::Button(button) if button.action == action && button.label == label));
            }

        }
    }

    #[test]
    fn now_playing_without_artist_moves_the_application_label() {
        let mut item = media("", false);
        item.app = "Synthetic application ".repeat(40);
        let source = item.app.as_ptr();
        let nodes = now_playing_nodes(false, Some(item));
        let NodeKind::Caption(detail) = &nodes[6].kind else { panic!("caption") };
        assert_eq!(detail.as_ptr(), source, "application label was cloned");
    }
    #[test]
    fn configured_timer_node_values_and_actions_match_state() {
        use timer_state::{TimerKind, view_configured};
        for (widget, kind, setting, expected) in [
            ("timer", TimerKind::Timer, Some("300"), "05:00"),
            ("pomodoro", TimerKind::Pomodoro, Some("45"), "45:00"),
            ("stopwatch", TimerKind::Stopwatch, None, "00:00"),
        ] {
            let ready = timer_nodes(widget, view_configured(kind, "", 100, setting));
            assert!(matches!(&ready[5].kind, NodeKind::Text(value) if value == expected));
            assert!(matches!(&ready[8].kind, NodeKind::Button(button) if button.action == "start"));
            let running = timer_nodes(widget, view_configured(kind, "running:100", 101, setting));
            assert!(matches!(&running[8].kind, NodeKind::Button(button) if button.action == "pause"));
            assert!(matches!(&running[9].kind, NodeKind::Button(button) if button.action == "reset"));
            let paused = timer_nodes(widget, view_configured(kind, "paused:1", 101, setting));
            assert!(matches!(&paused[8].kind, NodeKind::Button(button) if button.action == "resume"));
        }
        let done = timer_nodes("timer", view_configured(TimerKind::Timer, "running:100", 400, Some("300")));
        assert!(matches!(&done[5].kind, NodeKind::Text(value) if value == "00:00"));
        assert!(matches!(&done[8].kind, NodeKind::Button(button) if button.action == "restart" && button.label == "Restart"));
        assert!(matches!(&done[9].kind, NodeKind::Button(button) if button.action == "reset" && button.label == "Reset"));
        assert_eq!(done[7].children, vec![8, 9]);
        assert_eq!(done.len(), 10);
    }

    #[test]
    fn media_progress_uses_reported_seconds_without_changing_controls() {
        for compact in [false, true] {
            for (elapsed, length, expected, ratio) in [
                (0, 120, "00:00 / 02:00", 0.0),
                (32, 128, "00:32 / 02:08", 0.25),
                (3661, 7200, "1:01:01 / 2:00:00", 3661.0 / 7200.0),
                (u32::MAX, 120, "02:00 / 02:00", 1.0),
                (u32::MAX, u32::MAX, "1193046:28:15 / 1193046:28:15", 1.0),
            ] {
                let mut item = media("Artist", true);
                item.position = Some(MediaPosition { elapsed, length });
                let nodes = now_playing_nodes(compact, Some(item));
                assert!(matches!(&nodes[5].kind, NodeKind::Text(value) if value == "Synthetic track"));
                assert!(matches!(&nodes[6].kind, NodeKind::Caption(value) if value == "Artist · Synthetic player"));
                assert!(matches!(nodes[7].kind, NodeKind::Progress(value) if (value - ratio).abs() <= f32::EPSILON));
                assert!(matches!(&nodes[9].kind, NodeKind::Caption(value) if value == expected));
                assert!(matches!(&nodes[10].kind, NodeKind::Button(button) if button.action == "pause" && button.label == "Pause"));
                // WIT child indices must point forward; each non-root node
                // belongs to exactly one parent.
                let mut parents = vec![0; nodes.len()];
                for (index, node) in nodes.iter().enumerate() {
                    for child in &node.children {
                        let child = *child as usize;
                        assert!(child > index && child < nodes.len());
                        parents[child] += 1;
                    }
                }
                assert_eq!(parents[0], 0);
                assert!(parents[1..].iter().all(|count| *count == 1));
            }
        }
    }

    #[test]
    fn media_progress_unknown_length_omits_bar_and_paused_position_is_preserved() {
        for compact in [false, true] {
            let mut unknown = media("", false);
            unknown.position = Some(MediaPosition { elapsed: 99, length: 0 });
            let nodes = now_playing_nodes(compact, Some(unknown));
            assert_eq!(nodes.len(), 8);
            assert!(matches!(&nodes[7].kind, NodeKind::Button(button) if button.action == "play"));
            let mut paused = media("", false);
            paused.position = Some(MediaPosition { elapsed: 60, length: 120 });
            let nodes = now_playing_nodes(compact, Some(paused));
            assert!(matches!(nodes[7].kind, NodeKind::Progress(value) if value == 0.5));
            assert!(matches!(&nodes[10].kind, NodeKind::Button(button) if button.action == "play"));
        }
    }

    #[test]
    fn absent_media_has_no_unsupported_play_action() {
        for compact in [false, true] {
            let nodes = now_playing_nodes(compact, None);
            assert!(matches!(&nodes[5].kind, NodeKind::Text(value) if value == "No media playing"));
            assert!(matches!(&nodes[6].kind, NodeKind::Caption(value) if value == "No active media session"));
            assert_eq!(nodes.len(), 7);
            assert_eq!(nodes[0].children, vec![1, 6]);
            assert!(!nodes.iter().any(|n| matches!(&n.kind, NodeKind::Button(_) | NodeKind::Progress(_))));
        }
    }

    #[test]
    fn media_read_failure_is_distinct_safe_and_has_no_controls() {
        for compact in [false, true] {
            let absent = now_playing_result_nodes(compact, Ok(None));
            assert!(matches!(&absent[5].kind, NodeKind::Text(value) if value == "No media playing"));
            assert!(matches!(&absent[6].kind, NodeKind::Caption(value) if value == "No active media session"));

            let failed = now_playing_result_nodes(compact, Err("synthetic private backend detail".into()));
            assert!(matches!(&failed[5].kind, NodeKind::Text(value) if value == "Media session unavailable"));
            assert!(matches!(&failed[6].kind, NodeKind::Caption(value) if value == "Playback information unavailable"));
            assert_eq!(failed.len(), 7);
            assert_eq!(failed[0].children, vec![1, 6]);
            assert!(!failed.iter().any(|n| matches!(&n.kind, NodeKind::Button(_) | NodeKind::Progress(_))));
            assert!(!format!("{failed:?}").contains("synthetic private backend detail"));

            let active = now_playing_result_nodes(compact, Ok(Some(media("Artist", true))));
            assert!(matches!(&active[7].kind, NodeKind::Button(button) if button.action == "pause"));
            assert_eq!(format!("{active:?}"), format!("{:?}", now_playing_nodes(compact, Some(media("Artist", true)))));
        }
    }

}
