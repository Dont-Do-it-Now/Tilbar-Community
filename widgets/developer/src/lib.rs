// SPDX-License-Identifier: GPL-3.0-only

//! GitHub widgets backed by the public GitHub API. No account token or sample
//! value is used; the username is an explicit extension setting.

use std::cell::RefCell;
use serde_json::Value;

wit_bindgen::generate!({ world: "extension", path: "../../sdk/wit" });

fn icon(glyph: &str) -> Node {
    Node { kind: NodeKind::Icon(glyph.to_owned()), children: Vec::new() }
}

fn icon_for(widget: &str) -> &'static str {
    match widget {
        "leetcode-stats" => "\u{e945}",
        _ => "\u{e8a5}",
    }
}

struct App {
    pending: Option<(u32, String)>,
    asked_at: Option<u64>,
    value: Option<(String, String)>,
    error: Option<String>,
}

impl App {
    fn new() -> Self { Self { pending: None, asked_at: None, value: None, error: None } }

    fn request(&mut self, widget: &str, now: u64) {
        if self.pending.is_some() || self.asked_at.is_some_and(|at| now < at + 60) { return; }
        let Some(username) = setting("username") else {
            self.error = Some("Set a GitHub username.".into()); return;
        };
        let path = match widget {
            "github" | "github-overview" => format!("users/{username}"),
            "github-activity" => format!("users/{username}/events/public?per_page=10"),
            "leetcode-stats" => "graphql".into(),
            _ => return,
        };
        let (url, method, body, headers) = if widget == "leetcode-stats" {
            let query = format!(
                r#"{{"query":"query {{ matchedUser(username: \"{username}\") {{ submitStats {{ acSubmissionNum {{ difficulty count }} }} }} }}"}}"#
            );
            (
                "https://leetcode.com/graphql".into(),
                "POST".into(),
                Some(query),
                vec![Header { name: "Content-Type".into(), value: "application/json".into() }],
            )
        } else {
            (
                format!("https://api.github.com/{path}"),
                "GET".into(),
                None,
                vec![Header { name: "User-Agent".into(), value: "Tilbar".into() }],
            )
        };
        self.asked_at = Some(now);
        match fetch(&Request { method, url, headers, body }) {
            Ok(id) => self.pending = Some((id, widget.into())),
            Err(error) => self.error = Some(error),
        }
    }

    fn finish(&mut self, id: u32, result: Result<Response, String>) {
        // A late response must not consume the current request.
        if self.pending.as_ref().is_none_or(|(pending, _)| *pending != id) { return; }
        let Some((_, widget)) = self.pending.take() else { return; };
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                let parsed = serde_json::from_str::<Value>(&response.body).ok();
                let answer = match widget.as_str() {
                    "github-activity" => parsed.and_then(|value| value.as_array().map(|events| {
                        (format!("{} events", events.len()), "Public activity".into())
                    })),
                    "leetcode-stats" => parsed.and_then(|value| {
                        let stats = value.get("data")?.get("matchedUser")?.get("submitStats")?.get("acSubmissionNum")?.as_array()?;
                        let accepted = stats.iter().find(|item| item.get("difficulty").and_then(Value::as_str) == Some("All"))?.get("count")?.as_u64()?;
                        Some((format!("{accepted} accepted"), "LeetCode submissions".into()))
                    }),
                    _ => parsed.and_then(|value| {
                        let repos = value.get("public_repos")?.as_u64()?;
                        let followers = value.get("followers")?.as_u64()?;
                        Some((format!("{repos} repos"), format!("{followers} followers")))
                    }),
                };
                if let Some(answer) = answer { self.value = Some(answer); self.error = None; }
                else { self.error = Some("GitHub response is incomplete.".into()); }
            }
            Ok(response) => self.error = Some(format!("GitHub answered {}.", response.status)),
            Err(error) => self.error = Some(format!("GitHub unavailable: {error}")),
        }
    }

    fn render(&self, widget: &str) -> Vec<Node> {
        let Some((value, detail)) = &self.value else {
            let title = match widget {
                "github-activity" => "GitHub Activity",
                "github-overview" => "GitHub Overview",
                "leetcode-stats" => "LeetCode Stats",
                _ => "GitHub",
            };
            return vec![
                Node { kind: NodeKind::Column, children: vec![1, 6, 7] },
                Node { kind: NodeKind::Row, children: vec![2, 3, 4, 5] },
                icon(icon_for(widget)),
                Node { kind: NodeKind::Text(title.into()), children: Vec::new() },
                Node { kind: NodeKind::Spacer, children: Vec::new() },
                Node { kind: NodeKind::Caption("--".into()), children: Vec::new() },
                Node { kind: NodeKind::Caption(self.error.clone().unwrap_or_else(|| "Loading provider…".into())), children: Vec::new() },
                Node { kind: NodeKind::Progress(0.), children: Vec::new() },
            ];
        };
        let title = match widget {
            "github-activity" => "GitHub Activity",
            "github-overview" => "GitHub Overview",
            "leetcode-stats" => "LeetCode Stats",
            _ => "GitHub",
        };
        vec![
            Node { kind: NodeKind::Column, children: vec![1, 6] },
            Node { kind: NodeKind::Row, children: vec![2, 3, 4, 5] },
            icon(icon_for(widget)),
            Node { kind: NodeKind::Text(title.into()), children: Vec::new() },
            Node { kind: NodeKind::Spacer, children: Vec::new() },
            Node { kind: NodeKind::Text(value.clone()), children: Vec::new() },
            Node { kind: NodeKind::Caption(detail.clone()), children: Vec::new() },
        ]
    }
}

thread_local! { static APP: RefCell<App> = RefCell::new(App::new()); }

struct Developer;
impl Guest for Developer {
    fn render(widget: String) -> Vec<Node> {
        let name = widget.rsplit('.').next().unwrap_or(widget.as_str());
        APP.with_borrow_mut(|app| { app.request(name, now()); app.render(name) })
    }
    fn fetched(id: u32, result: Result<Response, String>) { APP.with_borrow_mut(|app| app.finish(id, result)); }
    fn settings_changed() { APP.with_borrow_mut(|app| { *app = App::new(); }); }
    fn activate(_: String, _: String) {}
    fn answer(_: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_: String) {}
    fn shortcut(_: String) {}
}

export!(Developer);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_change_and_stale_callback_do_not_discard_new_request() {
        APP.with_borrow_mut(|app| {
            *app = App::new();
            app.pending = Some((1, "github".into()));
        });
        Developer::settings_changed();
        APP.with_borrow_mut(|app| {
            assert!(app.pending.is_none());
            app.pending = Some((2, "github".into()));
            app.finish(1, Err("Old settings".into()));
            assert_eq!(app.pending.as_ref().map(|p| p.0), Some(2));
            app.finish(2, Err("Current settings".into()));
            assert!(app.pending.is_none());
            assert!(app.error.as_ref().unwrap().contains("Current settings"));
        });
    }
}
