// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tilbar contributors.

//! Live system meter widgets backed by Tilbar's restricted WIT host API.

wit_bindgen::generate!({
    world: "extension",
    path: "../../sdk/wit",
});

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

fn progress(value: f32) -> Node {
    Node {
        kind: NodeKind::Progress(value.clamp(0., 1.)),
        children: Vec::new(),
    }
}

fn icon(glyph: &str) -> Node {
    Node {
        kind: NodeKind::Icon(glyph.to_owned()),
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
    Node { kind: NodeKind::Column, children }
}

fn spacer() -> Node {
    Node { kind: NodeKind::Spacer, children: Vec::new() }
}

fn meter(style: MeterStyle, value: f32, label: String) -> Vec<Node> {
    vec![
        row(vec![1]),
        Node {
            kind: NodeKind::Meter(Meter { style, value, label }),
            children: Vec::new(),
        },
    ]
}

fn valid_fraction(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn percent(value: f32) -> String {
    format!("{:.0}%", if value == 0. { 0. } else { value * 100. })
}

fn battery_variant(name: &str, glyph: &str, battery: Option<Battery>) -> Vec<Node> {
    let Some(battery) = battery else {
        return render_meter(name, glyph, 0., "No battery".to_owned());
    };
    let (value, detail) = if battery.percent <= 100 {
        let state = if battery.plugged_in { " · plugged in" } else { "" };
        (battery.percent as f32 / 100., format!("{}%{state}", battery.percent))
    } else {
        (0., "Meter unavailable".to_owned())
    };
    match name {
        "Battery Core" => render_core_battery(glyph, value, detail),
        "Battery Dots" => render_dot_battery(glyph, value, detail),
        "Battery Gauge" => render_gauge_battery(glyph, value, detail),
        "Battery Ring" => render_ring_battery(glyph, value, detail),
        _ => render_meter(name, glyph, value, detail),
    }
}

fn render_core_battery(glyph: &str, value: f32, detail: String) -> Vec<Node> {
    let _ = glyph;
    meter(MeterStyle::Core, value, detail)
}

fn render_dot_battery(glyph: &str, value: f32, detail: String) -> Vec<Node> {
    let _ = glyph;
    meter(MeterStyle::Dots, value, detail)
}

fn render_gauge_battery(glyph: &str, value: f32, detail: String) -> Vec<Node> {
    let _ = glyph;
    meter(MeterStyle::Gauge, value, detail)
}

fn render_ring_battery(glyph: &str, value: f32, detail: String) -> Vec<Node> {
    let _ = glyph;
    meter(MeterStyle::Ring, value, detail)
}

fn day_progress() -> Vec<Node> {
    const DAY_SECONDS: u64 = 24 * 60 * 60;
    let seconds = now() % DAY_SECONDS;
    let value = seconds as f32 / DAY_SECONDS as f32;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    render_meter("Day Progress", "\u{e8a9}", value, format!("{hours:02}:{minutes:02}"))
}

fn render_meter(title: &str, glyph: &str, value: f32, detail: String) -> Vec<Node> {
    vec![
        column(vec![1, 5]),
        row(vec![2, 3, 4]),
        icon(glyph),
        text(title.to_owned()),
        spacer(),
        row(vec![6, 7]),
        caption(detail),
        progress(value),
    ]
}

/// Keep only the three visible rows in stable descending order. Equal
/// readings retain host order, just as the previous stable full sort did.
fn top_processes(processes: Vec<ProcessUsage>, by_cpu: bool) -> [Option<ProcessUsage>; 3] {
    let mut top: [Option<ProcessUsage>; 3] = [None, None, None];
    for process in processes {
        // A missing/corrupt CPU measurement is not a top CPU process.
        // RAM is independent and must still consider that process.
        if by_cpu && !valid_fraction(process.cpu) {
            continue;
        }
        let rank = top.iter().position(|current| {
            current.as_ref().is_none_or(|current| {
                if by_cpu {
                    process.cpu.total_cmp(&current.cpu).is_gt()
                } else {
                    process.memory > current.memory
                }
            })
        });
        if let Some(rank) = rank {
            let mut incoming = Some(process);
            for slot in &mut top[rank..] {
                std::mem::swap(slot, &mut incoming);
            }
        }
    }
    top
}

fn render_processes(title: &str, glyph: &str, by_cpu: bool) -> Vec<Node> {
    process_nodes(title, glyph, by_cpu, system_processes())
}

fn process_nodes(title: &str, glyph: &str, by_cpu: bool, observed: Result<Vec<ProcessUsage>, String>) -> Vec<Node> {
    let mut nodes = vec![column(Vec::new()), row(vec![2, 3, 4]), icon(glyph), text(title.to_owned()), spacer()];
    let mut children = vec![1];
    // Distinguish a failed host call, an observed empty list and a
    // nonempty list with no valid CPU samples. Never show host error
    // details in the desktop widget. RAM remains independently usable.
    let (processes, empty_status) = match observed {
        Err(_) => (Vec::new(), "Process list unavailable"),
        Ok(processes) if processes.is_empty() => (processes, "No process data"),
        Ok(processes) => (processes, if by_cpu { "CPU readings unavailable" } else { "No process data" }),
    };
    for process in top_processes(processes, by_cpu).into_iter().flatten() {
        let start = nodes.len() as u32;
        let detail = if by_cpu {
            percent(process.cpu)
        } else {
            process_memory_detail(process.memory)
        };
        nodes.push(row(vec![start + 1, start + 2, start + 3, start + 4]));
        nodes.push(caption("•".to_owned()));
        nodes.push(text(process.name));
        nodes.push(spacer());
        nodes.push(caption(detail));
        children.push(start);
    }
    if children.len() == 1 {
        let start = nodes.len() as u32;
        nodes.push(row(vec![start + 1]));
        nodes.push(caption(empty_status.to_owned()));
        children.push(start);
    }
    nodes[0].children = children;
    nodes
}

fn process_memory_detail(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024. && unit + 1 < UNITS.len() {
        value /= 1024.;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

fn append_network_rate(output: &mut String, rate: Option<f64>) {
    use std::fmt::Write;
    let Some(mut value) = rate.filter(|value| value.is_finite() && *value >= 0.) else {
        output.push_str("--");
        return;
    };
    if value == 0. {
        output.push_str("0 B/s");
        return;
    }
    // A positive sub-tenth reading must not be displayed as idle.
    if value < 0.1 {
        output.push_str("<0.1 B/s");
        return;
    }
    const UNITS: [&str; 7] = ["B/s", "KiB/s", "MiB/s", "GiB/s", "TiB/s", "PiB/s", "EiB/s"];
    let mut unit = 0;
    while value >= 1024. && unit + 1 < UNITS.len() {
        value /= 1024.;
        unit += 1;
    }
    // Bound the caption even for an implausibly huge but finite host value.
    if value >= 1e6 {
        let _ = write!(output, "{value:.1e} {}", UNITS[unit]);
    } else {
        let _ = write!(output, "{value:.1} {}", UNITS[unit]);
    }
}

fn network_detail(received: Option<f64>, sent: Option<f64>) -> String {
    if received.is_none() && sent.is_none() {
        return "Waiting for first reading".to_owned();
    }
    let mut detail = String::with_capacity(48);
    detail.push_str("↓ ");
    append_network_rate(&mut detail, received);
    detail.push_str(" · ↑ ");
    append_network_rate(&mut detail, sent);
    detail
}

fn render_snapshot(name: &str, meters: Meters) -> Vec<Node> {
    match name {
        "cpu" => {
            let (value, detail) = match meters.cpu {
                Some(value) if valid_fraction(value) => (value.max(0.), percent(value)),
                Some(_) => (0., "Meter unavailable".to_owned()),
                None => (0., "Waiting for first reading".to_owned()),
            };
            render_meter("CPU", "\u{e9d9}", value, detail)
        }
        "ram" => {
            if meters.memory_total == 0 || meters.memory_used > meters.memory_total {
                return render_meter("RAM", "\u{e950}", 0., "Meter unavailable".to_owned());
            }
            let total = meters.memory_total as f32;
            let value = meters.memory_used as f32 / total;
            let used_gb = meters.memory_used as f64 / 1_073_741_824.;
            let total_gb = meters.memory_total as f64 / 1_073_741_824.;
            render_meter("RAM", "\u{e950}", value, format!("{used_gb:.1} / {total_gb:.1} GB"))
        }
        "network" => render_meter("Network", "\u{e774}", 0., network_detail(meters.received, meters.sent)),
        "battery" => battery_variant("Battery", "\u{e83f}", meters.battery),
        "battery-core" => battery_variant("Battery Core", "\u{e83f}", meters.battery),
        "battery-dots" => battery_variant("Battery Dots", "\u{e83f}", meters.battery),
        "battery-gauge" => battery_variant("Battery Gauge", "\u{e83f}", meters.battery),
        "battery-ring" => battery_variant("Battery Ring", "\u{e83f}", meters.battery),
        _ => render_meter(name, "\u{e9d9}", 0., "Unknown meter".to_owned()),
    }
}

struct SystemMeters;

impl Guest for SystemMeters {
    fn render(widget: String) -> Vec<Node> {
        let name = widget.rsplit('.').next().unwrap_or(widget.as_str());
        // These widgets have independent data sources. Do not hide them
        // when the CPU/memory/network snapshot is temporarily unavailable.
        match name {
            "top-cpu" => return render_processes("Top CPU", "\u{e9d9}", true),
            "top-ram" => return render_processes("Top RAM", "\u{e950}", false),
            "day-progress" => return day_progress(),
            _ => {}
        }
        let Ok(meters) = system_meters() else {
            return render_meter(name, "\u{e9d9}", 0., "Meter unavailable".to_owned());
        };
        render_snapshot(name, meters)
    }

    fn activate(_widget: String, _action: String) {}
    fn fetched(_request: u32, _outcome: Result<Response, String>) {}
    fn settings_changed() {}
    fn answer(_query: String) -> Vec<Answer> { Vec::new() }
    fn run_answer(_id: String) {}
    fn shortcut(_id: String) {}
}

export!(SystemMeters);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_rows_match_stable_sort() {
        for count in [0, 1, 2, 3, 4, 127, 4096] {
            for by_cpu in [false, true] {
                let fixture = || (0..count).map(|i| ProcessUsage {
                    name: format!("process-{i}"),
                    cpu: match i {
                        1 | 3 => f32::NAN,
                        2 => f32::INFINITY,
                        _ => ((i * 197 + 3) % 127) as f32 / 127.,
                    },
                    memory: ((i * 17) % 31) as u64,
                }).collect::<Vec<_>>();
                let mut expected = fixture();
                if by_cpu {
                    expected.retain(|p| p.cpu.is_finite() && (0.0..=1.0).contains(&p.cpu));
                    expected.sort_by(|a,b| b.cpu.total_cmp(&a.cpu));
                } else {
                    expected.sort_by_key(|p| std::cmp::Reverse(p.memory));
                }
                let actual = top_processes(fixture(), by_cpu);
                assert_eq!(
                    actual.into_iter().flatten().map(|p| p.name).collect::<Vec<_>>(),
                    expected.into_iter().take(3).map(|p| p.name).collect::<Vec<_>>()
                );
            }
        }
    }

    fn process_captions(nodes: &[Node]) -> Vec<&str> {
        nodes.iter().filter_map(|node| match &node.kind {
            NodeKind::Caption(value) if value != "•" => Some(value.as_str()),
            _ => None,
        }).collect()
    }

    #[test]
    fn process_list_error_empty_and_invalid_cpu_are_distinct() {
        for by_cpu in [false, true] {
            let title = if by_cpu {"Top CPU"} else {"Top RAM"};
            let unavailable = process_nodes(title, "", by_cpu, Err("synthetic private host detail".into()));
            assert_eq!(process_captions(&unavailable), ["Process list unavailable"]);
            assert!(!format!("{unavailable:?}").contains("synthetic private"));
            let empty = process_nodes(title, "", by_cpu, Ok(vec![]));
            assert_eq!(process_captions(&empty), ["No process data"]);
        }
        let invalid_cpu = || vec![ProcessUsage{name:"invalid".into(),cpu:f32::NAN,memory:1024}];
        let invalid = process_nodes("Top CPU", "", true, Ok(invalid_cpu()));
        assert_eq!(process_captions(&invalid), ["CPU readings unavailable"]);
        let ram = process_nodes("Top RAM", "", false, Ok(invalid_cpu()));
        assert_eq!(process_captions(&ram), ["1.0 KiB"]);
        let genuine_zero = process_nodes("Top CPU", "", true,
            Ok(vec![ProcessUsage{name:"idle".into(),cpu:0.,memory:0}]));
        assert_eq!(process_captions(&genuine_zero), ["0%"]);
    }

    #[test]
    fn process_memory_uses_adaptive_units_without_false_zero() {
        let nodes = process_nodes("Top RAM", "", false, Ok(vec![
            ProcessUsage {name:"small".into(),cpu:0.,memory:64},
            ProcessUsage {name:"medium".into(),cpu:0.,memory:2_097_152},
            ProcessUsage {name:"large".into(),cpu:0.,memory:1_073_741_824},
        ]));
        assert_eq!(process_captions(&nodes), ["1.0 GiB", "2.0 MiB", "64 B"]);
        let zero = process_nodes("Top RAM", "", false, Ok(vec![ProcessUsage{name:"zero".into(),cpu:0.,memory:0}]));
        assert_eq!(process_captions(&zero), ["0 B"]);
    }

    #[test]
    fn process_memory_boundaries_and_render_tree_are_valid() {
        for (bytes, expected) in [
            (0, "0 B"), (1, "1 B"), (1023, "1023 B"), (1024, "1.0 KiB"),
            (1 << 20, "1.0 MiB"), (1 << 30, "1.0 GiB"), (1 << 40, "1.0 TiB"),
            (1 << 50, "1.0 PiB"), (1 << 60, "1.0 EiB"), (u64::MAX, "16.0 EiB"),
        ] {
            assert_eq!(process_memory_detail(bytes), expected);
        }
        for nodes in [
            process_nodes("Top RAM", "", false, Err("private".into())),
            process_nodes("Top RAM", "", false, Ok(vec![])),
            process_nodes("Top CPU", "", true, Ok(vec![ProcessUsage{name:"invalid".into(),cpu:f32::NAN,memory:0}])),
            process_nodes("Top RAM", "", false, Ok((0..4).map(|i| ProcessUsage{name:i.to_string(),cpu:0.,memory:i}).collect())),
        ] {
            let mut parents = vec![0usize; nodes.len()];
            for (i, node) in nodes.iter().enumerate() {
                for &child in &node.children {
                    let child = child as usize;
                    assert!(child > i && child < nodes.len());
                    parents[child] += 1;
                }
            }
            assert_eq!(parents[0], 0);
            assert!(parents[1..].iter().all(|&count| count == 1));
        }
    }

    fn snapshot() -> Meters {
        Meters {
            cpu: Some(0.5),
            memory_used: 1_073_741_824,
            memory_total: 2_147_483_648,
            battery: Some(Battery { percent: 42, plugged_in: true }),
            received: Some(1_048_576.),
            sent: Some(2_097_152.),
        }
    }

    fn detail(nodes: &[Node]) -> &str {
        nodes.iter().find_map(|node| match &node.kind {
            NodeKind::Caption(value) => Some(value.as_str()),
            NodeKind::Meter(meter) => Some(meter.label.as_str()),
            _ => None,
        }).expect("meter description")
    }

    fn fraction(nodes: &[Node]) -> f32 {
        nodes.iter().find_map(|node| match &node.kind {
            NodeKind::Progress(value) => Some(*value),
            NodeKind::Meter(meter) => Some(meter.value),
            _ => None,
        }).expect("meter fraction")
    }

    fn check_meter(nodes: &[Node], description: &str, value: f32) {
        assert_eq!(detail(nodes), description);
        assert_eq!(fraction(nodes), value);
        assert!(fraction(nodes).is_finite() && (0.0..=1.0).contains(&fraction(nodes)));
    }

    #[test]
    fn cpu_initial_missing_and_invalid_are_not_reported_as_zero() {
        let mut meters = snapshot();
        meters.cpu = None;
        check_meter(&render_snapshot("cpu", meters), "Waiting for first reading", 0.);
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 1.01] {
            let mut meters = snapshot();
            meters.cpu = Some(value);
            check_meter(&render_snapshot("cpu", meters), "Meter unavailable", 0.);
        }
        for (value, label) in [(0., "0%"), (-0., "0%"), (0.42, "42%"), (1., "100%")] {
            let mut meters = snapshot();
            meters.cpu = Some(value);
            check_meter(&render_snapshot("cpu", meters), label, value);
        }
    }

    #[test]
    fn ram_zero_total_and_inconsistent_counts_are_not_reported_as_valid() {
        for (used, total) in [(0, 0), (1, 0), (2, 1), (u64::MAX, u64::MAX - 1)] {
            let mut meters = snapshot();
            meters.memory_used = used;
            meters.memory_total = total;
            check_meter(&render_snapshot("ram", meters), "Meter unavailable", 0.);
        }
        check_meter(&render_snapshot("ram", snapshot()), "1.0 / 2.0 GB", 0.5);
        let mut meters = snapshot();
        meters.memory_used = 0;
        check_meter(&render_snapshot("ram", meters), "0.0 / 2.0 GB", 0.);
        let mut meters = snapshot();
        meters.memory_used = meters.memory_total;
        check_meter(&render_snapshot("ram", meters), "2.0 / 2.0 GB", 1.);
    }

    #[test]
    fn network_initial_partial_and_invalid_rates_are_distinguished_from_idle() {
        let cases = [
            (None, None, "Waiting for first reading"),
            (Some(0.), Some(0.), "↓ 0 B/s · ↑ 0 B/s"),
            (Some(-0.), Some(-0.), "↓ 0 B/s · ↑ 0 B/s"),
            (Some(0.), None, "↓ 0 B/s · ↑ --"),
            (None, Some(1_048_576.), "↓ -- · ↑ 1.0 MiB/s"),
            (Some(f64::NAN), Some(f64::INFINITY), "↓ -- · ↑ --"),
            (Some(-1.), Some(0.), "↓ -- · ↑ 0 B/s"),
            (Some(1_048_576.), Some(2_097_152.), "↓ 1.0 MiB/s · ↑ 2.0 MiB/s"),
        ];
        for (received, sent, label) in cases {
            let mut meters = snapshot();
            meters.received = received;
            meters.sent = sent;
            check_meter(&render_snapshot("network", meters), label, 0.);
        }
    }

    #[test]
    fn network_rates_show_low_traffic_and_independent_iec_units() {
        let cases = [
            (Some(64.), Some(2048.), "↓ 64.0 B/s · ↑ 2.0 KiB/s"),
            (Some(0.04), Some(1_048_576.), "↓ <0.1 B/s · ↑ 1.0 MiB/s"),
            (Some(0.1), Some(1_073_741_824.), "↓ 0.1 B/s · ↑ 1.0 GiB/s"),
            (Some(1024.), Some(1023.), "↓ 1.0 KiB/s · ↑ 1023.0 B/s"),
            (Some(f64::MIN_POSITIVE), Some(f64::NAN), "↓ <0.1 B/s · ↑ --"),
            (Some(1024_f64.powi(4)), Some(1024_f64.powi(5)), "↓ 1.0 TiB/s · ↑ 1.0 PiB/s"),
            (Some(1024_f64.powi(6)), Some(-1.), "↓ 1.0 EiB/s · ↑ --"),
        ];
        for (received, sent, expected) in cases {
            let mut meters = snapshot();
            meters.received = received;
            meters.sent = sent;
            check_meter(&render_snapshot("network", meters), expected, 0.);
        }
    }

    #[test]
    fn network_extreme_finite_caption_is_bounded_and_not_zero() {
        let detail = network_detail(Some(f64::MAX), Some(f64::MAX));
        assert!(detail.len() < 80);
        assert!(detail.contains("EiB/s"));
        assert!(!detail.contains("0 B/s"));
    }

    #[test]
    fn battery_invalid_percentage_is_unavailable_without_losing_the_variant() {
        let variants = ["battery", "battery-core", "battery-dots", "battery-gauge", "battery-ring"];
        for (index, name) in variants.into_iter().enumerate() {
            let mut meters = snapshot();
            meters.battery = Some(Battery { percent: 255, plugged_in: true });
            let nodes = render_snapshot(name, meters);
            check_meter(&nodes, "Meter unavailable", 0.);
            let valid = render_snapshot(name, snapshot());
            check_meter(&valid, "42% · plugged in", 0.42);
            for view in [&nodes, &valid] {
                if index > 0 {
                    assert!(matches!((&view[1].kind, index),
                        (NodeKind::Meter(Meter { style: MeterStyle::Core, .. }), 1)
                        | (NodeKind::Meter(Meter { style: MeterStyle::Dots, .. }), 2)
                        | (NodeKind::Meter(Meter { style: MeterStyle::Gauge, .. }), 3)
                        | (NodeKind::Meter(Meter { style: MeterStyle::Ring, .. }), 4)));
                }
            }
        }
        let mut meters = snapshot();
        meters.battery = None;
        check_meter(&render_snapshot("battery", meters), "No battery", 0.);
    }

    #[test]
    fn top_cpu_excludes_invalid_values_but_ram_retains_the_same_processes() {
        let fixture = || vec![
            ProcessUsage { name: "invalid nan".into(), cpu: f32::NAN, memory: 50 },
            ProcessUsage { name: "invalid high".into(), cpu: 1.1, memory: 60 },
            ProcessUsage { name: "invalid negative".into(), cpu: -0.1, memory: 70 },
            ProcessUsage { name: "idle".into(), cpu: 0., memory: 10 },
        ];
        let cpu: Vec<_> = top_processes(fixture(), true).into_iter().flatten().map(|p| p.name).collect();
        assert_eq!(cpu, ["idle"]);
        let ram: Vec<_> = top_processes(fixture(), false).into_iter().flatten().map(|p| p.name).collect();
        assert_eq!(ram, ["invalid negative", "invalid high", "invalid nan"]);
        let invalid_only = fixture().into_iter().filter(|p| p.cpu != 0.).collect();
        assert!(top_processes(invalid_only, true).into_iter().all(|slot| slot.is_none()));
    }

}
