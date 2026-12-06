//! Hand-drawn SVG charts. Every chart has labels or a table, so colour is never the only signal.
use crate::domain::stats::{Bucket, Tally};
use dioxus::prelude::*;

const W: f64 = 320.0;
const H: f64 = 140.0;

#[component]
pub fn Legend(ongoing: bool) -> Element {
    rsx! {
        p { class: "legend",
            span { class: "k s2" }
            "Done "
            if ongoing {
                span { class: "k s1" }
                "On-going "
            }
            span { class: "k s0" }
            "Not done"
        }
    }
}

#[component]
pub fn Columns(buckets: Vec<Bucket>, onpick: EventHandler<usize>) -> Element {
    let max = buckets
        .iter()
        .map(|b| b.tally.total())
        .max()
        .unwrap_or(0)
        .max(1);
    let step = W / buckets.len().max(1) as f64;
    let width = (step * 0.6).max(2.0);
    let every = if buckets.len() > 14 { 5 } else { 1 };
    let bars: Vec<(usize, f64, Vec<(f64, f64, u8)>, String)> = buckets
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut y = H;
            let parts = [
                (b.tally.done, 2u8),
                (b.tally.ongoing, 1),
                (b.tally.not_done, 0),
            ]
            .into_iter()
            .map(|(n, c)| {
                let h = f64::from(n) / f64::from(max) * (H - 14.0);
                y -= h;
                (y, h, c)
            })
            .collect();
            let label = if i % every == 0 {
                b.label.clone()
            } else {
                String::new()
            };
            (i, i as f64 * step, parts, label)
        })
        .collect();
    rsx! {
        svg { view_box: "0 0 320 160", width: "100%", "role": "img", "aria-label": "Goals per period by status",
            line { x1: "0", y1: "{H}", x2: "{W}", y2: "{H}", class: "grid" }
            text { x: "0", y: "10", "{max}" }
            for (i, x, parts, label) in bars {
                g { onclick: move |_| onpick.call(i),
                    rect { x: "{x}", y: "0", width: "{step}", height: "{H}", fill: "transparent" }
                    for (y, h, c) in parts { rect { class: "s{c}", x: "{x + (step - width) / 2.0}", y: "{y}", width: "{width}", height: "{h}" } }
                    text { x: "{x + step / 2.0}", y: "154", "text-anchor": "middle", "{label}" }
                }
            }
        }
    }
}

#[component]
pub fn Trend(buckets: Vec<Bucket>) -> Element {
    let step = W / buckets.len().max(1) as f64;
    let points: Vec<(f64, f64)> = buckets
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            b.tally
                .percent()
                .map(|p| ((i as f64 + 0.5) * step, 110.0 - f64::from(p)))
        })
        .collect();
    let line = points
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    rsx! {
        svg { view_box: "0 0 320 120", width: "100%", "role": "img", "aria-label": "Percent achieved over time",
            line { x1: "0", y1: "10", x2: "320", y2: "10", class: "grid" }
            line { x1: "0", y1: "110", x2: "320", y2: "110", class: "grid" }
            text { x: "0", y: "9", "100%" }
            text { x: "0", y: "119", "0%" }
            polyline { points: "{line}", class: "trend" }
            for (x, y) in points { circle { cx: "{x}", cy: "{y}", r: "2.5", class: "s1" } }
        }
    }
}

#[component]
pub fn Donut(tally: Tally) -> Element {
    let total = f64::from(tally.total().max(1));
    let mut used = 0.0;
    let arcs: Vec<(f64, f64, u8)> = [(tally.done, 2u8), (tally.ongoing, 1), (tally.not_done, 0)]
        .into_iter()
        .map(|(n, c)| {
            let share = f64::from(n) / total * 100.0;
            let arc = (share, 25.0 - used, c);
            used += share;
            arc
        })
        .collect();
    let centre = tally.percent().map_or("–".to_string(), |p| format!("{p}%"));
    rsx! {
        svg { class: "donut", view_box: "0 0 42 42", "role": "img", "aria-label": "Status share",
            for (share, offset, c) in arcs {
                circle { class: "ring r{c}", cx: "21", cy: "21", r: "15.915", "stroke-dasharray": "{share} {100.0 - share}", "stroke-dashoffset": "{offset}" }
            }
            text { x: "21", y: "23", "text-anchor": "middle", class: "centre", "{centre}" }
        }
        p { "Done {tally.done} · Ongoing {tally.ongoing} · Not done {tally.not_done}" }
    }
}

#[component]
pub fn Heatmap(buckets: Vec<Bucket>, week_start: u32, onpick: EventHandler<usize>) -> Element {
    let blanks = buckets
        .first()
        .map_or(0, |b| (b.from.weekday() + 7 - week_start) % 7);
    rsx! {
        div { class: "cal heat",
            for _ in 0..blanks { span {} }
            for (i, b) in buckets.iter().enumerate() {
                button { class: b.tally.percent().map_or("h-none".to_string(), |p| format!("h{}", p / 25)), onclick: move |_| onpick.call(i),
                    "{b.from.day}"
                    small { {b.tally.percent().map_or("–".to_string(), |p| format!("{p}%"))} }
                }
            }
        }
    }
}
