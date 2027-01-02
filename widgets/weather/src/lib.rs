use std::cell::RefCell;

use serde_json::Value;

wit_bindgen::generate!({ world: "extension", path: "../../sdk/wit" });

struct App {
    pending: Option<u32>,
    asked_at: Option<u64>,
    answer: Option<(f64, u64, String)>,
    forecast: Option<(f64, f64)>,
    error: Option<String>,
}

impl App {
    fn new() -> Self {
        Self { pending: None, asked_at: None, answer: None, forecast: None, error: None }
    }

    fn request(&mut self, now: u64) {
        if self.pending.is_some() || self.asked_at.is_some_and(|at| now < at + 30) { return; }
        let Some(latitude) = setting("latitude") else { self.error = Some("Set latitude and longitude.".into()); return; };
        let Some(longitude) = setting("longitude") else { self.error = Some("Set latitude and longitude.".into()); return; };
        let unit = setting("unit").unwrap_or_else(|| "celsius".into());
        let url = format!("https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=1&timezone=auto&temperature_unit={unit}");
        self.asked_at = Some(now);
        match fetch(&Request { method: "GET".into(), url, headers: Vec::new(), body: None }) {
            Ok(id) => self.pending = Some(id), Err(error) => self.error = Some(error),
        }
    }

    fn finish(&mut self, id: u32, result: Result<Response, String>, now: u64) {
        if self.pending != Some(id) { return; }
        self.pending = None;
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                let parsed = serde_json::from_str::<Value>(&response.body).ok();
                let current = parsed.as_ref().and_then(|v| v.get("current"));
                let temperature = current.and_then(|v| v.get("temperature_2m")).and_then(Value::as_f64);
                let code = current.and_then(|v| v.get("weather_code")).and_then(Value::as_u64);
                if let (Some(temperature), Some(code)) = (temperature, code) {
                    let daily = parsed.as_ref().and_then(|v| v.get("daily"));
                    let high = daily
                        .and_then(|v| v.get("temperature_2m_max"))
                        .and_then(Value::as_array)
                        .and_then(|v| v.first())
                        .and_then(Value::as_f64);
                    let low = daily
                        .and_then(|v| v.get("temperature_2m_min"))
                        .and_then(Value::as_array)
                        .and_then(|v| v.first())
                        .and_then(Value::as_f64);
                    self.answer = Some((temperature, now, sky(code).into()));
                    self.forecast = high.zip(low);
                    self.error = None;
                } else { self.error = Some("Weather response is incomplete.".into()); }
            }
            Ok(response) => self.error = Some(format!("Weather service answered {}.", response.status)),
            Err(error) => self.error = Some(format!("Weather unavailable: {error}")),
        }
    }

    fn render(&self, widget: &str) -> Vec<Node> {
        let unit = if self.answer.is_some() && setting("unit").as_deref() == Some("fahrenheit") { "°F" } else { "°C" };
        self.render_with_unit(widget, unit)
    }

    fn render_with_unit(&self, widget: &str, unit: &str) -> Vec<Node> {
        let Some((temperature, _, sky)) = &self.answer else {
            let title = match widget {
                "today-forecast" => "Today & Forecast",
                "weather-status" => "Weather Status",
                "temperature" => "Temperature",
                _ => "Weather",
            };
            return vec![
                Node { kind: NodeKind::Column, children: vec![1, 6, 7] },
                Node { kind: NodeKind::Row, children: vec![2, 3, 4, 5] },
                Node { kind: NodeKind::Icon("\u{e706}".into()), children: Vec::new() },
                Node { kind: NodeKind::Text(title.into()), children: Vec::new() },
                Node { kind: NodeKind::Spacer, children: Vec::new() },
                Node { kind: NodeKind::Caption("--°".into()), children: Vec::new() },
                Node { kind: NodeKind::Caption(self.error.clone().unwrap_or_else(|| "Loading weather…".into())), children: Vec::new() },
                Node { kind: NodeKind::Progress(0.), children: Vec::new() },
            ];
        };
        let main = Node { kind: NodeKind::Text(format!("{temperature:.0}{unit}")), children: Vec::new() };
        let header = Node { kind: NodeKind::Row, children: vec![3, 4, 2, 7] };
        let title = Node {
            kind: NodeKind::Text(match widget {
                "today-forecast" => "Today & Forecast",
                "weather-status" => "Weather Status",
                "temperature" => "Temperature",
                _ => "Weather",
            }.into()),
            children: Vec::new(),
        };
        let spacer = Node { kind: NodeKind::Spacer, children: Vec::new() };
        // An earlier successful observation remains useful after a failed
        // refresh, but it must not be presented as current weather.
        let sky_caption = if self.error.is_some() {
            format!("Last known · {sky} · Refresh failed")
        } else {
            sky.clone()
        };
        let status = Node { kind: NodeKind::Caption(sky_caption), children: Vec::new() };
        if widget == "today-forecast" {
            let forecast = self.forecast.map_or_else(
                || "Forecast unavailable".to_owned(),
                |(high, low)| format!("High {high:.0}{unit} · Low {low:.0}{unit}"),
            );
            vec![
                Node { kind: NodeKind::Column, children: vec![1, 5, 6] },
                Node { kind: NodeKind::Row, children: vec![3, 4, 2, 7] },
                main,
                title,
                spacer,
                status,
                Node { kind: NodeKind::Caption(forecast), children: Vec::new() },
                Node { kind: NodeKind::Icon("\u{e706}".into()), children: Vec::new() },
            ]
        } else {
            vec![
                Node { kind: NodeKind::Column, children: vec![1, 5] },
                header,
                main,
                title,
                spacer,
                status,
                Node { kind: NodeKind::Spacer, children: Vec::new() },
                Node { kind: NodeKind::Icon("\u{e706}".into()), children: Vec::new() },
            ]
        }
    }
}

fn sky(code: u64) -> &'static str {
    match code { 0 => "Clear", 1..=3 => "Cloudy", 45 | 48 => "Fog", 51..=67 | 80..=82 => "Rain", 71..=77 | 85 | 86 => "Snow", 95 | 96 | 99 => "Storm", _ => "Unknown" }
}

thread_local! { static APP: RefCell<App> = RefCell::new(App::new()); }

struct Weather;
impl Guest for Weather {
    fn render(widget: String) -> Vec<Node> { let now = now(); APP.with_borrow_mut(|app| { app.request(now); app.render(&widget) }) }
    fn fetched(id: u32, result: Result<Response, String>) { let now = now(); APP.with_borrow_mut(|app| app.finish(id, result, now)); }
    fn settings_changed() { APP.with_borrow_mut(|app| { *app = App::new(); }); }
    fn activate(_: String, _: String) {}
    fn answer(_: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_: String) {}
    fn shortcut(_: String) {}
}

export!(Weather);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_change_invalidates_inflight_weather_response() {
        APP.with_borrow_mut(|app| {
            *app = App::new();
            app.pending = Some(1);
            app.asked_at = Some(10);
            app.error = Some("Old provider error".into());
        });
        Weather::settings_changed();
        APP.with_borrow_mut(|app| {
            assert!(app.pending.is_none());
            assert!(app.error.is_none());
            app.pending = Some(2);
            app.finish(1, Ok(Response { status: 200, body: r#"{"current":{"temperature_2m":25,"weather_code":0}}"#.into() }), 20);
            assert_eq!(app.pending, Some(2));
            assert!(app.answer.is_none());
            app.finish(2, Ok(Response { status: 200, body: r#"{"current":{"temperature_2m":10,"weather_code":0}}"#.into() }), 21);
            assert_eq!(app.answer.as_ref().map(|a| a.0), Some(10.0));
        });
    }

    fn visible_captions(nodes: &[Node]) -> Vec<&str> {
        fn visit<'a>(nodes: &'a [Node], index: usize, captions: &mut Vec<&'a str>) {
            let node = &nodes[index];
            if let NodeKind::Caption(value) = &node.kind { captions.push(value); }
            for &child in &node.children { visit(nodes, child as usize, captions); }
        }
        let mut captions = Vec::new();
        visit(nodes, 0, &mut captions);
        captions
    }

    #[test]
    fn every_weather_variant_includes_visible_sky_status() {
        let mut app = App::new();
        app.pending = Some(1);
        app.finish(1, Ok(Response { status: 200, body: r#"{"current":{"temperature_2m":25,"weather_code":0}}"#.into() }), 10);
        for widget in ["weather-status", "today-forecast", "weather", "temperature"] {
            let nodes = app.render_with_unit(widget, "°C");
            assert!(visible_captions(&nodes).contains(&"Clear"), "{widget}");
        }
    }

    #[test]
    fn last_known_weather_is_labeled_after_failed_refresh_and_clears_on_success() {
        let mut app = App::new();
        app.pending = Some(1);
        app.finish(1, Ok(Response { status: 200, body: r#"{"current":{"temperature_2m":25,"weather_code":0},"daily":{"temperature_2m_max":[30],"temperature_2m_min":[20]}}"#.into() }), 10);
        app.pending = Some(2);
        app.finish(2, Err("synthetic private provider detail".into()), 40);
        assert_eq!(app.answer.as_ref().map(|a| a.0), Some(25.0));
        for widget in ["weather-status", "today-forecast", "weather", "temperature"] {
            let nodes = app.render_with_unit(widget, "°C");
            let captions = visible_captions(&nodes);
            assert!(captions.iter().any(|text| text.contains("Last known") && text.contains("Clear")), "{widget}: {captions:?}");
            assert!(captions.iter().all(|text| !text.contains("synthetic private")), "{widget}");
        }
        app.pending = Some(3);
        app.finish(3, Ok(Response { status: 200, body: r#"{"current":{"temperature_2m":12,"weather_code":3}}"#.into() }), 70);
        let nodes = app.render_with_unit("weather-status", "°C");
        assert!(visible_captions(&nodes).contains(&"Cloudy"));
        assert!(visible_captions(&nodes).iter().all(|text| !text.contains("Last known")));
        assert_eq!(app.answer.as_ref().map(|a| a.0), Some(12.0));
    }
}
