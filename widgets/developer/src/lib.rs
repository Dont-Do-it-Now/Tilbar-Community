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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Query {
    Profile,
    Activity,
    LeetCode,
}

impl Query {
    fn from_widget(widget: &str) -> Option<Self> {
        match widget {
            "github" | "github-overview" => Some(Self::Profile),
            "github-activity" => Some(Self::Activity),
            "leetcode-stats" => Some(Self::LeetCode),
            _ => None,
        }
    }

    fn provider(self) -> &'static str {
        if self == Self::LeetCode { "LeetCode" } else { "GitHub" }
    }
}

#[derive(Default)]
struct Reading {
    asked_at: Option<u64>,
    value: Option<(String, String)>,
    error: Option<String>,
}

struct App {
    // Keep one tracked request at a time, but never conflate the three
    // different response schemas or their refresh cadence.
    pending: Option<(u32, Query)>,
    readings: [Reading; 3],
}

impl App {
    fn new() -> Self {
        Self { pending: None, readings: std::array::from_fn(|_| Reading::default()) }
    }

    fn request(&mut self, widget: &str, now: u64) {
        self.request_with(widget, now, || setting("username"), fetch);
    }

    fn request_with(
        &mut self,
        widget: &str,
        now: u64,
        username: impl FnOnce() -> Option<String>,
        send: impl FnOnce(&Request) -> Result<u32, String>,
    ) {
        let Some(query) = Query::from_widget(widget) else { return; };
        let reading = &mut self.readings[query as usize];
        if self.pending.is_some() || reading.asked_at.is_some_and(|at| now.saturating_sub(at) < 60) {
            return;
        }
        let Some(username) = username() else {
            reading.error = Some(format!("Set a {} username.", query.provider()));
            return;
        };
        let path = match query {
            Query::Profile => format!("users/{username}"),
            Query::Activity => format!("users/{username}/events/public?per_page=10"),
            Query::LeetCode => "graphql".into(),
        };
        let (url, method, body, headers) = if query == Query::LeetCode {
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
        reading.asked_at = Some(now);
        match send(&Request { method, url, headers, body }) {
            Ok(id) => self.pending = Some((id, query)),
            Err(error) => reading.error = Some(error),
        }
    }

    fn finish(&mut self, id: u32, result: Result<Response, String>, now: u64) {
        // A late response must not consume the current request.
        if self.pending.as_ref().is_none_or(|(pending, _)| *pending != id) { return; }
        let Some((_, query)) = self.pending.take() else { return; };
        let reading = &mut self.readings[query as usize];
        // Measure cooldown from completion too: a slow request must not
        // immediately claim the next turn and starve other visible widgets.
        reading.asked_at = Some(now);
        let provider = query.provider();
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                let parsed = serde_json::from_str::<Value>(&response.body).ok();
                let answer = match query {
                    Query::Activity => parsed.and_then(|value| value.as_array().map(|events| {
                        (format!("{} events", events.len()), "Public activity".into())
                    })),
                    Query::LeetCode => parsed.and_then(|value| {
                        let stats = value.get("data")?.get("matchedUser")?.get("submitStats")?.get("acSubmissionNum")?.as_array()?;
                        let accepted = stats.iter().find(|item| item.get("difficulty").and_then(Value::as_str) == Some("All"))?.get("count")?.as_u64()?;
                        Some((format!("{accepted} accepted"), "LeetCode submissions".into()))
                    }),
                    Query::Profile => parsed.and_then(|value| {
                        let repos = value.get("public_repos")?.as_u64()?;
                        let followers = value.get("followers")?.as_u64()?;
                        Some((format!("{repos} repos"), format!("{followers} followers")))
                    }),
                };
                if let Some(answer) = answer { reading.value = Some(answer); reading.error = None; }
                else { reading.error = Some(format!("{provider} response is incomplete.")); }
            }
            Ok(response) => reading.error = Some(format!("{provider} answered {}.", response.status)),
            Err(error) => reading.error = Some(format!("{provider} unavailable: {error}")),
        }
    }

    fn render(&self, widget: &str) -> Vec<Node> {
        let reading = Query::from_widget(widget).map(|query| &self.readings[query as usize]);
        let Some((value, detail)) = reading.and_then(|reading| reading.value.as_ref()) else {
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
                Node { kind: NodeKind::Caption(reading.and_then(|reading| reading.error.clone()).unwrap_or_else(|| "Loading provider…".into())), children: Vec::new() },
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
            Node { kind: NodeKind::Caption(if reading.is_some_and(|reading| reading.error.is_some()) {
                format!("{detail} · Last reading")
            } else { detail.clone() }), children: Vec::new() },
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
    fn fetched(id: u32, result: Result<Response, String>) { APP.with_borrow_mut(|app| app.finish(id, result, now())); }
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

    fn labels(nodes: Vec<Node>) -> Vec<String> {
        nodes.into_iter().filter_map(|node| match node.kind {
            NodeKind::Text(text) | NodeKind::Caption(text) => Some(text),
            _ => None,
        }).collect()
    }

    fn response(body: &str) -> Result<Response, String> {
        Ok(Response { status: 200, body: body.into() })
    }

    #[test]
    fn responses_only_update_their_widget_and_profile_alias() {
        let mut app = App::new();
        app.pending = Some((1, Query::Profile));
        app.finish(1, response(r#"{"public_repos":17,"followers":9}"#), 100);
        assert_eq!(labels(app.render("github")), ["GitHub", "17 repos", "9 followers"]);
        assert_eq!(labels(app.render("github-overview")), ["GitHub Overview", "17 repos", "9 followers"]);
        assert_eq!(labels(app.render("github-activity")), ["GitHub Activity", "--", "Loading provider…"]);
        assert_eq!(labels(app.render("leetcode-stats")), ["LeetCode Stats", "--", "Loading provider…"]);
        app.pending = Some((2, Query::Activity));
        app.finish(2, response("[{},{}]"), 100);
        app.pending = Some((3, Query::LeetCode));
        app.finish(3, response(r#"{"data":{"matchedUser":{"submitStats":{"acSubmissionNum":[{"difficulty":"All","count":12}]}}}}"#), 100);
        assert_eq!(labels(app.render("github")), ["GitHub", "17 repos", "9 followers"]);
        assert_eq!(labels(app.render("github-activity")), ["GitHub Activity", "2 events", "Public activity"]);
        assert_eq!(labels(app.render("leetcode-stats")), ["LeetCode Stats", "12 accepted", "LeetCode submissions"]);
    }

    #[test]
    fn failed_refresh_is_local_and_preserves_marked_last_value() {
        let mut app = App::new();
        app.pending = Some((1, Query::Profile));
        app.finish(1, response(r#"{"public_repos":17,"followers":9}"#), 100);
        app.pending = Some((2, Query::Activity));
        app.finish(2, Err("synthetic unavailable".into()), 100);
        assert_eq!(labels(app.render("github")), ["GitHub", "17 repos", "9 followers"]);
        assert!(labels(app.render("github-activity")).iter().any(|v| v.contains("unavailable")));
        app.pending = Some((3, Query::Profile));
        app.finish(3, Err("synthetic failure".into()), 100);
        assert!(labels(app.render("github")).iter().any(|v| v.contains("Last reading")));
        app.pending = Some((4, Query::Profile));
        app.finish(4, response(r#"{"public_repos":18,"followers":10}"#), 160);
        assert_eq!(labels(app.render("github-overview")), ["GitHub Overview", "18 repos", "10 followers"]);
        assert!(labels(app.render("github-activity")).iter().any(|v| v.contains("unavailable")));
    }

    #[test]
    fn request_slots_share_only_identical_profile_and_keep_single_inflight() {
        let mut app = App::new();
        let username = || Some("fixture-user".into());
        let blocked = |_: &Request| -> Result<u32, String> { panic!("unexpected request") };
        app.request_with("github", 100, username, |request| {
            assert_eq!(request.method, "GET");
            assert_eq!(request.url, "https://api.github.com/users/fixture-user");
            Ok(10)
        });
        app.request_with("github-activity", 100, username, blocked);
        // Slow profile completion does not monopolize the next render turn.
        app.finish(10, response(r#"{"public_repos":17,"followers":9}"#), 1000);
        app.request_with("github-overview", 1000, username, blocked);
        app.request_with("github-activity", 1000, username, |request| {
            assert_eq!(request.url, "https://api.github.com/users/fixture-user/events/public?per_page=10");
            Ok(11)
        });
        app.request_with("leetcode-stats", 1000, username, blocked);
        app.finish(11, response("[]"), 1000);
        app.request_with("leetcode-stats", 1000, username, |request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.url, "https://leetcode.com/graphql");
            assert!(request.body.as_deref().unwrap().contains("fixture-user"));
            Ok(12)
        });
        app.finish(12, Err("synthetic unavailable".into()), 1000);
        for widget in ["github", "github-overview", "github-activity", "leetcode-stats"] {
            app.request_with(widget, 1059, username, blocked);
        }
        app.request_with("github-overview", 1060, username, |_| Ok(13));
        assert_eq!(app.pending, Some((13, Query::Profile)));
        // Reversed clock and maximum timestamp cannot wrap cooldown.
        app.finish(13, response(r#"{"public_repos":17,"followers":9}"#), u64::MAX);
        app.request_with("github", u64::MAX, username, blocked);
        app.request_with("github", 0, username, blocked);
    }

    #[test]
    fn aliases_and_errors_do_not_leak_after_settings_reset() {
        APP.with_borrow_mut(|app| {
            *app = App::new();
            app.pending = Some((1, Query::Profile));
            app.finish(1, response(r#"{"public_repos":17,"followers":9}"#), 100);
            app.pending = Some((2, Query::LeetCode));
            app.finish(2, Err("synthetic unavailable".into()), 100);
        });
        Developer::settings_changed();
        APP.with_borrow_mut(|app| {
            assert!(app.pending.is_none());
            for widget in ["github", "github-overview", "github-activity", "leetcode-stats"] {
                let labels = labels(app.render(widget));
                assert_eq!(&labels[1..], ["--", "Loading provider…"]);
            }
            assert!(app.readings.iter().all(|reading| reading.asked_at.is_none()));
        });
    }

    #[test]
    fn settings_change_and_stale_callback_do_not_discard_new_request() {
        APP.with_borrow_mut(|app| {
            *app = App::new();
            app.pending = Some((1, Query::Profile));
        });
        Developer::settings_changed();
        APP.with_borrow_mut(|app| {
            assert!(app.pending.is_none());
            app.pending = Some((2, Query::Profile));
            app.finish(1, Err("Old settings".into()), 100);
            assert_eq!(app.pending.as_ref().map(|p| p.0), Some(2));
            app.finish(2, Err("Current settings".into()), 100);
            assert!(app.pending.is_none());
            assert!(app.readings[Query::Profile as usize].error.as_ref().unwrap().contains("Current settings"));
        });
    }
}
