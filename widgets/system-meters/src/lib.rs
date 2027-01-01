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

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.)
}

fn battery_variant(name: &str, glyph: &str, battery: Option<Battery>) -> Vec<Node> {
    let Some(battery) = battery else {
        return render_meter(name, glyph, 0., "No battery".to_owned());
    };
    let value = battery.percent as f32 / 100.;
    let state = if battery.plugged_in { " · plugged in" } else { "" };
    let detail = format!("{}%{state}", battery.percent);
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
    let mut nodes = vec![column(Vec::new()), row(vec![2, 3, 4]), icon(glyph), text(title.to_owned()), spacer()];
    let mut children = vec![1];
    let processes = system_processes().unwrap_or_default();
    for process in top_processes(processes, by_cpu).into_iter().flatten() {
        let start = nodes.len() as u32;
        let detail = if by_cpu {
            format!("{:.0}%", process.cpu * 100.)
        } else {
            format!("{:.1} GB", process.memory as f64 / 1_073_741_824.)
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
        nodes.push(caption("No process data".to_owned()));
        children.push(start);
    }
    nodes[0].children = children;
    nodes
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
        match name {
            "cpu" => {
                let value = meters.cpu.unwrap_or_default();
                render_meter("CPU", "\u{e9d9}", value, percent(value))
            }
            "ram" => {
                let total = meters.memory_total.max(1) as f32;
                let value = meters.memory_used as f32 / total;
                let used_gb = meters.memory_used as f64 / 1_073_741_824.;
                let total_gb = meters.memory_total as f64 / 1_073_741_824.;
                render_meter("RAM", "\u{e950}", value, format!("{used_gb:.1} / {total_gb:.1} GB"))
            }
            "network" => {
                let received = meters.received.unwrap_or_default().max(0.) / 1_048_576.;
                let sent = meters.sent.unwrap_or_default().max(0.) / 1_048_576.;
                render_meter("Network", "\u{e774}", 0., format!("↓ {received:.1} · ↑ {sent:.1} MB/s"))
            }
            "battery" => battery_variant("Battery", "\u{e83f}", meters.battery),
            "battery-core" => battery_variant("Battery Core", "\u{e83f}", meters.battery),
            "battery-dots" => battery_variant("Battery Dots", "\u{e83f}", meters.battery),
            "battery-gauge" => battery_variant("Battery Gauge", "\u{e83f}", meters.battery),
            "battery-ring" => battery_variant("Battery Ring", "\u{e83f}", meters.battery),
            _ => render_meter(name, "\u{e9d9}", 0., "Unknown meter".to_owned()),
        }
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
}
