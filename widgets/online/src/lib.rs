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
                    youtube_entry(&response.body)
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
        let title = widget_title(widget);
        let Some((value, detail)) = self.values.get(widget) else {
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
        // Cached or partial values are useful, but a failed refresh must
        // not make them appear current. Do not echo raw provider error text.
        let detail = if self.errors.contains_key(widget) {
            format!("Last available · {detail}")
        } else {
            detail.clone()
        };
        vec![
            Node { kind: NodeKind::Column, children: vec![1, 6] },
            Node { kind: NodeKind::Row, children: vec![2, 3, 4, 5] },
            icon(icon_for(widget)),
            Node { kind: NodeKind::Text(title.into()), children: Vec::new() },
            Node { kind: NodeKind::Spacer, children: Vec::new() },
            Node { kind: NodeKind::Text(value.clone()), children: Vec::new() },
            Node { kind: NodeKind::Caption(detail), children: Vec::new() },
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

fn widget_title(widget: &str) -> &'static str {
    match widget {
        "currency" => "Currency",
        "crypto" => "Crypto",
        "sunrise-sunset" => "Sunrise & Sunset",
        "stock-watchlist" => "Stock Watchlist",
        _ => "YouTube",
    }
}

// A small Atom-feed text extractor, not a general XML parser. Walk tags
// without allocating, so comments/CDATA/quoted attributes cannot be
// mistaken for video entries. DTDs/other declarations are not interpreted.
struct XmlTag<'a> {
    name: &'a str,
    start: usize,
    end: usize,
    closing: bool,
    empty: bool,
}

fn next_xml_tag<'a>(body: &'a str, cursor: &mut usize) -> Option<XmlTag<'a>> {
    let bytes = body.as_bytes();
    loop {
        let start = *cursor + body.get(*cursor..)?.find('<')?;
        let tail = &body[start..];
        let special = if tail.starts_with("<!--") { Some(("-->", 4)) }
            else if tail.starts_with("<![CDATA[") { Some(("]]>", 9)) }
            else if tail.starts_with("<?") { Some(("?>", 2)) }
            else if tail.starts_with("<!") { return None; }
            else { None };
        if let Some((end, prefix)) = special {
            *cursor = start + prefix + tail.get(prefix..)?.find(end)? + end.len();
            continue;
        }
        let mut idx = start + 1;
        let mut quote = None;
        while idx < bytes.len() {
            let byte = bytes[idx];
            match quote {
                Some(mark) if byte == mark => quote = None,
                Some(_) => {}
                None if matches!(byte, b'"' | b'\'') => quote = Some(byte),
                None if byte == b'>' => break,
                None if byte == b'<' => return None,
                None => {}
            }
            idx += 1;
        }
        if idx == bytes.len() { return None; }
        *cursor = idx + 1;
        let inside = &body[start + 1..idx];
        let (closing, raw) = match inside.strip_prefix('/') {
            Some(rest) => (true, rest),
            None => (false, inside),
        };
        let name_end = raw.find(|ch: char| ch.is_ascii_whitespace() || ch == '/').unwrap_or(raw.len());
        let name = &raw[..name_end];
        if name.is_empty() { return None; }
        return Some(XmlTag { name, start, end: *cursor, closing, empty: raw.trim_end().ends_with('/') });
    }
}

fn element_contents<'a>(body: &'a str, opening: XmlTag<'a>, cursor: &mut usize) -> Option<&'a str> {
    if opening.closing { return None; }
    if opening.empty { return Some(""); }
    let mut depth = 1;
    while let Some(tag) = next_xml_tag(body, cursor) {
        if tag.name != opening.name { continue; }
        if tag.closing {
            depth -= 1;
            if depth == 0 { return Some(&body[opening.end..tag.start]); }
        } else if !tag.empty {
            depth += 1;
        }
    }
    None
}

fn decode_xml_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let (digits, radix) = if let Some(hex) = entity.strip_prefix("#x") {
                if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
                (hex, 16)
            } else {
                let decimal = entity.strip_prefix('#')?;
                if decimal.is_empty() || !decimal.bytes().all(|b| b.is_ascii_digit()) { return None; }
                (decimal, 10)
            };
            let code = u32::from_str_radix(digits, radix).ok()?;
            // XML 1.0 character ranges; invalid references stay literal.
            if !matches!(code, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF) {
                return None;
            }
            char::from_u32(code)
        }
    }
}

fn decode_xml_text(value: &str) -> String {
    if !value.contains('&') { return value.to_owned(); }
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(offset) = rest.find('&') {
        output.push_str(&rest[..offset]);
        rest = &rest[offset..];
        // The supported entity names and numeric Unicode references fit
        // in this bounded lookahead; avoid quadratic scans on malformed text.
        if let Some(end) = rest.as_bytes().iter().take(16).position(|&b| b == b';')
            && let Some(ch) = decode_xml_entity(&rest[1..end])
        {
            output.push(ch);
            rest = &rest[end + 1..];
        } else {
            output.push('&');
            rest = &rest[1..];
        }
    }
    output.push_str(rest);
    output
}

fn decode_xml_value(value: &str) -> String {
    if let Some(cdata) = value.strip_prefix("<![CDATA[").and_then(|tail| tail.strip_suffix("]]>")) {
        return cdata.to_owned();
    }
    decode_xml_text(value)
}

fn youtube_entry(body: &str) -> Option<(String, String)> {
    let mut cursor = 0;
    loop {
        let tag = next_xml_tag(body, &mut cursor)?;
        if tag.name == "entry" && !tag.closing {
            if tag.empty { return None; }
            break;
        }
    }

    // Capture the three fields on one pass through the first entry, then
    // decode only the selected title and timestamp. Never search the
    // channel metadata or subsequent entries for a missing field.
    let mut title = None;
    let mut media_title = None;
    let mut published = None;
    loop {
        let tag = next_xml_tag(body, &mut cursor)?;
        if tag.name == "entry" {
            if tag.closing { break; }
            // Nested entries are not video fields of this entry.
            element_contents(body, tag, &mut cursor)?;
            continue;
        }
        if tag.closing { continue; }
        let target = match tag.name {
            "title" => &mut title,
            "media:title" => &mut media_title,
            "published" => &mut published,
            _ => continue,
        };
        let contents = element_contents(body, tag, &mut cursor)?;
        if target.is_none() {
            *target = Some(contents);
        }
    }
    let title = media_title.map(decode_xml_value).filter(|title| !title.trim().is_empty())
        .or_else(|| title.map(decode_xml_value).filter(|title| !title.trim().is_empty()))?;
    let published = published.map(decode_xml_value).unwrap_or_else(|| "Latest video".into());
    Some((title, published))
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

    fn text_at(nodes: &[Node], index: usize) -> &str {
        match &nodes[index].kind {
            NodeKind::Text(value) | NodeKind::Caption(value) => value.as_str(),
            _ => panic!("expected display text at {index}"),
        }
    }

    fn youtube_response(body: &str) -> Result<Response, String> {
        Ok(Response { status: 200, body: body.into() })
    }

    #[test]
    fn youtube_uses_first_video_entry_not_feed_or_later_entry_title() {
        let mut app = App::new();
        app.pending = Some((1, "youtube".into()));
        app.finish(1, youtube_response(r#"
            <feed><title>Channel name</title><published>feed time</published>
              <entry><title>First &amp;lt; &quot;Q&quot; &#x1F600;</title>
                <published>2027-01-01T12:34:00Z</published></entry>
              <entry><media:title>Second video</media:title><published>later entry</published></entry>
            </feed>"#), 10);
        let nodes = app.render("youtube");
        assert_eq!(text_at(&nodes, 3), "YouTube");
        assert_eq!(text_at(&nodes, 5), "First &lt; \"Q\" 😀");
        assert_eq!(text_at(&nodes, 6), "2027-01-01T12:34:00Z");
    }

    #[test]
    fn youtube_media_title_is_preferred_within_first_entry_and_empty_feed_is_not_a_video() {
        let mut app = App::new();
        app.pending = Some((1, "youtube".into()));
        app.finish(1, youtube_response(r#"<feed><title>Channel</title><entry xml:lang="en">
            <title>Fallback title</title><media:title>Media &amp; title</media:title></entry></feed>"#), 10);
        let nodes = app.render("youtube");
        assert_eq!(text_at(&nodes, 3), "YouTube");
        assert_eq!(text_at(&nodes, 5), "Media & title");
        assert_eq!(text_at(&nodes, 6), "Latest video");

        let mut empty = App::new();
        empty.pending = Some((2, "youtube".into()));
        empty.finish(2, youtube_response("<feed><title>Channel only</title></feed>"), 10);
        assert!(empty.values.get("youtube").is_none());
        assert_eq!(text_at(&empty.render("youtube"), 5), "--");
    }

    #[test]
    fn online_widget_titles_do_not_change_when_data_arrives() {
        for (widget, title) in [("currency", "Currency"), ("crypto", "Crypto"),
            ("sunrise-sunset", "Sunrise & Sunset"), ("stock-watchlist", "Stock Watchlist"),
            ("youtube", "YouTube")] {
            let mut app = App::new();
            assert_eq!(text_at(&app.render(widget), 3), title);
            app.values.insert(widget.into(), ("synthetic value".into(), "synthetic detail".into()));
            let nodes = app.render(widget);
            assert_eq!(text_at(&nodes, 3), title);
            assert_eq!(text_at(&nodes, 5), "synthetic value");
            assert_eq!(text_at(&nodes, 6), "synthetic detail");
        }
    }

    #[test]
    fn cached_results_show_last_available_status_on_failed_refresh_and_recover() {
        let mut app = App::new();
        app.pending = Some((1, "youtube".into()));
        app.finish(1, youtube_response("<feed><entry><title>First</title></entry></feed>"), 10);
        app.pending = Some((2, "youtube".into()));
        app.finish(2, Err("synthetic private provider detail".into()), 40);
        let nodes = app.render("youtube");
        assert_eq!(text_at(&nodes, 5), "First");
        assert!(text_at(&nodes, 6).contains("Last available"));
        assert!(!text_at(&nodes, 6).contains("synthetic private"));

        app.pending = Some((3, "youtube".into()));
        app.finish(3, youtube_response("<feed><entry><title>New</title></entry></feed>"), 70);
        let nodes = app.render("youtube");
        assert_eq!(text_at(&nodes, 5), "New");
        assert_eq!(text_at(&nodes, 6), "Latest video");

        for widget in ["currency", "crypto", "sunrise-sunset", "stock-watchlist"] {
            app.values.insert(widget.into(), ("synthetic value".into(), "Provider".into()));
            app.errors.insert(widget.into(), "synthetic private error".into());
            let nodes = app.render(widget);
            assert_eq!(text_at(&nodes, 5), "synthetic value");
            assert_eq!(text_at(&nodes, 6), "Last available · Provider");
        }
    }

    #[test]
    fn xml_entities_are_decoded_once_and_malformed_entities_remain_literal() {
        assert_eq!(decode_xml_value("&amp;lt; &lt; &gt; &quot; &apos; &#65; &#x1F600; &unknown; &#0;"), "&lt; < > \" ' A 😀 &unknown; &#0;");
        assert_eq!(decode_xml_value("한글 &amp no-semicolon &"), "한글 &amp no-semicolon &");
    }


    #[test]
    fn entry_scan_ignores_comments_and_keeps_cdata_literal() {
        let body = r#"<feed><!-- <entry><title>Fake</title></entry> -->
            <entry source="a > b"><title type="text"><![CDATA[First &amp; title]]></title></entry>
            <entry><title>Later</title></entry></feed>"#;
        let mut app = App::new();
        app.pending = Some((1, "youtube".into()));
        app.finish(1, youtube_response(body), 10);
        assert_eq!(text_at(&app.render("youtube"), 5), "First &amp; title");
    }


    #[test]
    fn malformed_or_unrelated_xml_cannot_supply_a_later_video_title() {
        let duplicate = "<feed><entry><title>First</title><title><media:title>Misnested</media:title></title></entry></feed>";
        assert_eq!(youtube_entry(duplicate).as_ref().map(|value| value.0.as_str()), Some("First"));
        for body in [
            "<feed><entry><published>time</published></entry><entry><title>Later</title></entry></feed>",
            "<feed><entry><title>Unclosed entry</title></feed>",
            "<!DOCTYPE feed SYSTEM 'synthetic.dtd'><feed><entry><title>Title</title></entry></feed>",
        ] {
            assert!(youtube_entry(body).is_none(), "{body}");
        }
    }

}
