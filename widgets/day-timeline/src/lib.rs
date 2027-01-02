// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tilbar contributors.

//! A live community widget that renders the current position in the day.

wit_bindgen::generate!({
    world: "extension",
    path: "../../sdk/wit",
});

mod timeline;

const DAY_SECONDS: u64 = 24 * 60 * 60;

fn text(value: String) -> Node {
    Node {
        kind: NodeKind::Text(value),
        children: Vec::new(),
    }
}

fn caption(value: String) -> Node {
    Node {
        kind: NodeKind::Caption(value),
        children: Vec::new(),
    }
}

fn row(children: Vec<u32>) -> Node {
    Node {
        kind: NodeKind::Row,
        children,
    }
}

fn column(children: Vec<u32>) -> Node {
    Node {
        kind: NodeKind::Column,
        children,
    }
}

fn spacer() -> Node {
    Node {
        kind: NodeKind::Spacer,
        children: Vec::new(),
    }
}

fn progress(value: f32) -> Node {
    Node {
        kind: NodeKind::Progress(value),
        children: Vec::new(),
    }
}

fn icon(glyph: &str) -> Node {
    Node { kind: NodeKind::Icon(glyph.to_owned()), children: Vec::new() }
}

struct DayTimeline;

impl Guest for DayTimeline {
    fn render(_widget: String) -> Vec<Node> {
        let (seconds, zone) = timeline::timeline(now(), setting("utc_offset_minutes").as_deref());
        let hours = seconds / 3600;
        let minutes = (seconds % 3600) / 60;
        let day_progress = seconds as f32 / DAY_SECONDS as f32;
        vec![
            // The same tree is rendered as a full rail tile in the gallery
            // and collapses into the bar's compact pill when the host is
            // short. No screenshot or preview asset participates here.
            column(vec![1, 6, 7]),
            row(vec![2, 3, 4, 5]),
            icon("\u{e8a9}"),
            text("Day Timeline".to_owned()),
            spacer(),
            text(format!("{hours:02}:{minutes:02}")),
            progress(day_progress),
            caption(format!("{zone} · 00:00   06:00   12:00   18:00   24:00")),
        ]
    }

    fn activate(_widget: String, _action: String) {}

    fn fetched(_request: u32, _outcome: Result<Response, String>) {}

    fn settings_changed() {}

    fn answer(_query: String) -> Vec<Answer> {
        Vec::new()
    }

    fn run_answer(_id: String) {}

    fn shortcut(_id: String) {}
}

export!(DayTimeline);
