// SPDX-License-Identifier: GPL-3.0-only

//! Online widgets. Every value is obtained from the configured provider; an
//! absent setting or failed request is rendered as status, never as a sample.

use std::cell::RefCell;
use std::collections::HashMap;
use serde_json::Value;

wit_bindgen::generate!({ world: "extension", path: "../../sdk/wit" });

struct App {
    pending: Option<(u32, String)>,
    asked_at: HashMap<String, u64>,
    values: HashMap<String, (String, String)>,
    errors: HashMap<String, String>,
    stock_queue: Vec<String>,
    stock_values: Vec<String>,
}

impl App {
    fn new() -> Self {
        Self {
            pending: None,
            asked_at: HashMap::new(),
            values: HashMap::new(),
            errors: HashMap::new(),
            stock_queue: Vec::new(),
            stock_values: Vec::new(),
        }
    }

    fn request_stock_next(&mut self) {
        let Some(symbol) = self.stock_queue.pop() else { return; };
        let url = format!(
            "https://query1.finance.yahoo.com/v8/finance/chart/{symbol}?range=1d&interval=1d"
        );
        match fetch(&Request {
            method: "GET".into(),
            url,
            headers: vec![Header { name: "User-Agent".into(), value: "Tilbar".into() }],
            body: None,
        }) {
            Ok(id) => self.pending = Some((id, format!("stock-watchlist:{symbol}"))),
            Err(error) => {
                self.errors.insert("stock-watchlist".into(), error);
            }
        };
    }

    fn request(&mut self, widget: &str, now: u64) {
        if self.pending.is_some()
            || self.asked_at.get(widget).is_some_and(|at| now < *at + 60)
        {
            return;
        }
        if widget == "stock-watchlist" {
            let symbols = setting("symbols")
                .unwrap_or_else(|| "AAPL,MSFT,NVDA".into())
                .split(',')
                .map(str::trim)
                .filter(|symbol| !symbol.is_empty())
                .map(str::to_ascii_uppercase)
                .collect::<Vec<_>>();
            if symbols.is_empty() {
                self.errors.insert(widget.into(), "Set at least one stock symbol.".into());
                return;
            }
            self.asked_at.insert(widget.into(), now);
            self.stock_queue = symbols;
            self.stock_values.clear();
            self.errors.remove(widget);
            self.request_stock_next();
            return;
        }
        let (url, error) = match widget {
            "currency" => {
                let base = setting("base").unwrap_or_else(|| "USD".into());
                let quote = setting("quote").unwrap_or_else(|| "EUR".into());
                (format!("https://api.frankfurter.dev/v1/latest?base={base}&symbols={quote}"), None)
            }
            "crypto" => {
                let coin = setting("coin_id").unwrap_or_else(|| "bitcoin".into());
                let currency = setting("currency").unwrap_or_else(|| "usd".into());
                (format!("https://api.coingecko.com/api/v3/simple/price?ids={coin}&vs_currencies={currency}"), None)
            }
            "sunrise-sunset" => {
                let Some(latitude) = setting("latitude") else {
                    self.errors.insert(widget.into(), "Set latitude and longitude.".into()); return;
                };
                let Some(longitude) = setting("longitude") else {
                    self.errors.insert(widget.into(), "Set latitude and longitude.".into()); return;
                };
                (format!("https://api.sunrise-sunset.org/json?lat={latitude}&lng={longitude}&formatted=0"), None)
            }
            "youtube" => {
                let Some(channel) = setting("channel_id") else {
                    self.errors.insert(widget.into(), "Set a YouTube channel ID.".into()); return;
                };
                (format!("https://www.youtube.com/feeds/videos.xml?channel_id={channel}"), None)
            }
            _ => return,
        };
        if let Some(error) = error { self.errors.insert(widget.into(), error); return; }
        self.asked_at.insert(widget.to_owned(), now);
        match fetch(&Request { method: "GET".into(), url, headers: Vec::new(), body: None }) {
            Ok(id) => self.pending = Some((id, widget.to_owned())),
            Err(error) => { self.errors.insert(widget.into(), error); },
        }
    }

    fn finish(&mut self, id: u32, result: Result<Response, String>, now: u64) {
        // A late response must not consume the current request.
        if self.pending.as_ref().is_none_or(|(pending, _)| *pending != id) { return; }
        let Some((_, widget)) = self.pending.take() else { return; };
        if let Some(symbol) = widget.strip_prefix("stock-watchlist:") {
            self.finish_stock(symbol, result);
            if !self.stock_queue.is_empty() && self.errors.get("stock-watchlist").is_none() {
                self.request_stock_next();
            }
            if self.stock_queue.is_empty() && !self.stock_values.is_empty() {
                self.values.insert(
                    "stock-watchlist".into(),
                    (self.stock_values.join("   "), "Yahoo Finance".into()),
                );
            }
            return;
        }
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                let parsed = serde_json::from_str::<Value>(&response.body).ok();
                let answer = if widget == "currency" {
                    let rate = parsed.as_ref().and_then(|v| v.get("rates"))
                        .and_then(|v| v.as_object()).and_then(|v| v.values().next())
                        .and_then(Value::as_f64);
                    rate.map(|rate| (format!("{rate:.4}"), "Frankfurter".to_owned()))
                } else if widget == "crypto" {
                    let coin = setting("coin_id").unwrap_or_else(|| "bitcoin".into());
                    let currency = setting("currency").unwrap_or_else(|| "usd".into());
                    let price = parsed.as_ref().and_then(|v| v.get(&coin))
                        .and_then(|v| v.get(&currency)).and_then(Value::as_f64);
                    price.map(|price| (format!("{price:.2} {currency}"), coin))
                } else if widget == "sunrise-sunset" {
                    let sunrise = parsed.as_ref().and_then(|v| v.get("results"))
                        .and_then(|v| v.get("sunrise")).and_then(Value::as_str);
                    let sunset = parsed.as_ref().and_then(|v| v.get("results"))
                        .and_then(|v| v.get("sunset")).and_then(Value::as_str);
                    sunrise.zip(sunset).map(|(sunrise, sunset)|
                        (format_time(sunrise), format!("sunset {} UTC", format_time(sunset))))
                } else if widget == "stock-watchlist" {
                    parsed
                        .as_ref()
                        .and_then(|value| value.get("quoteResponse"))
                        .and_then(|value| value.get("result"))
                        .and_then(Value::as_array)
                        .and_then(|quotes| {
                            let mut shown = Vec::new();
                            for quote in quotes {
                                let symbol = quote.get("symbol").and_then(Value::as_str)?;
                                let price = quote
                                    .get("regularMarketPrice")
                                    .and_then(|value| value.get("raw"))
                                    .and_then(Value::as_f64)
                                    .or_else(|| {
                                        quote
                                            .get("regularMarketPrice")
                                            .and_then(Value::as_f64)
                                    })?;
                                shown.push(format!("{symbol} {price:.2}"));
                            }
                            (!shown.is_empty()).then(|| (shown.join("   "), "Yahoo Finance".into()))
                        })
                } else {
                    let title = xml_value(&response.body, "<media:title>", "</media:title>")
                        .or_else(|| xml_value(&response.body, "<title>", "</title>"));
                    let published = xml_value(&response.body, "<published>", "</published>");
                    title.map(|title| (title, published.unwrap_or_else(|| "Latest video".into())))
                };
                if let Some(answer) = answer {
                    self.values.insert(widget.clone(), answer);
                    self.errors.remove(&widget);
                    self.asked_at.insert(widget, now);
                } else { self.errors.insert(widget, "Provider response is incomplete.".into()); }
            }
            Ok(response) => { self.errors.insert(widget, format!("Provider answered {}.", response.status)); },
            Err(error) => { self.errors.insert(widget, format!("Provider unavailable: {error}")); },
        }
    }

    fn finish_stock(&mut self, symbol: &str, result: Result<Response, String>) {
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                let price = serde_json::from_str::<Value>(&response.body)
                    .ok()
                    .and_then(|value| {
                        let result = value.get("chart")?.get("result")?.get(0)?;
                        result.get("meta")?.get("regularMarketPrice")?.as_f64()
                    });
                if let Some(price) = price {
                    self.stock_values.push(format!("{symbol} {price:.2}"));
                } else {
                    self.errors.insert("stock-watchlist".into(), format!("No price for {symbol}."));
                    self.stock_queue.clear();
                }
            }
            Ok(response) => {
                self.errors.insert(
                    "stock-watchlist".into(),
                    format!("Yahoo Finance answered {}.", response.status),
                );
                self.stock_queue.clear();
            }
            Err(error) => {
                self.errors.insert("stock-watchlist".into(), format!("Yahoo Finance unavailable: {error}"));
                self.stock_queue.clear();
            }
        }
    }

    fn render(&self, widget: &str) -> Vec<Node> {
        let Some((value, detail)) = self.values.get(widget) else {
            let title = match widget {
                "currency" => "Currency",
                "crypto" => "Crypto",
                "sunrise-sunset" => "Sunrise & Sunset",
                "stock-watchlist" => "Stock Watchlist",
                _ => "YouTube",
            };
            return vec![
                Node { kind: NodeKind::Column, children: vec![1, 6, 7] },
                Node { kind: NodeKind::Row, children: vec![2, 3, 4, 5] },
                icon(icon_for(widget)),
                Node { kind: NodeKind::Text(title.into()), children: Vec::new() },
                Node { kind: NodeKind::Spacer, children: Vec::new() },
                Node { kind: NodeKind::Caption("--".into()), children: Vec::new() },
                Node { kind: NodeKind::Caption(self.errors.get(widget).cloned().unwrap_or_else(|| "Loading provider…".into())), children: Vec::new() },
                Node { kind: NodeKind::Progress(0.), children: Vec::new() },
            ];
        };
        let title = match widget {
            "currency" => "Currency",
            "crypto" => "Crypto",
            "stock-watchlist" => "Stock Watchlist",
            _ => "Sunrise & Sunset",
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

fn format_time(value: &str) -> String {
    value.get(11..16).unwrap_or(value).to_owned()
}

fn icon(glyph: &str) -> Node {
    Node { kind: NodeKind::Icon(glyph.to_owned()), children: Vec::new() }
}

fn icon_for(widget: &str) -> &'static str {
    match widget {
        "crypto" => "\u{e9d9}",
        "currency" => "\u{e8a5}",
        "stock-watchlist" => "\u{e945}",
        "sunrise-sunset" => "\u{e706}",
        _ => "\u{e8a5}",
    }
}

fn xml_value(body: &str, start: &str, end: &str) -> Option<String> {
    let from = body.find(start)? + start.len();
    let to = body[from..].find(end)? + from;
    Some(body[from..to].replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"))
}

thread_local! { static APP: RefCell<App> = RefCell::new(App::new()); }

struct Online;
impl Guest for Online {
    fn render(widget: String) -> Vec<Node> {
        let name = widget.rsplit('.').next().unwrap_or(widget.as_str());
        let now = now();
        APP.with_borrow_mut(|app| { app.request(name, now); app.render(name) })
    }

    fn fetched(id: u32, result: Result<Response, String>) {
        APP.with_borrow_mut(|app| app.finish(id, result, now()));
    }

    fn settings_changed() { APP.with_borrow_mut(|app| { *app = App::new(); }); }
    fn activate(_: String, _: String) {}
    fn answer(_: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_: String) {}
    fn shortcut(_: String) {}
}

export!(Online);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_change_and_stale_callback_do_not_discard_new_request() {
        APP.with_borrow_mut(|app| {
            *app = App::new();
            app.pending = Some((1, "currency".into()));
        });
        Online::settings_changed();
        APP.with_borrow_mut(|app| {
            assert!(app.pending.is_none());
            app.pending = Some((2, "currency".into()));
            app.finish(1, Err("Old settings".into()), 21);
            assert_eq!(app.pending.as_ref().map(|p| p.0), Some(2));
            app.finish(2, Err("Current settings".into()), 21);
            assert!(app.pending.is_none());
            assert!(app.errors.get("currency").unwrap().contains("Current settings"));
        });
    }
}
