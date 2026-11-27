//! Small SVG charts. Colours come from CSS so both themes are covered.

use dioxus::prelude::*;
use taskcore::stats::{Bucket, Tally};

const WIDTH: f64 = 320.0;
const HEIGHT: f64 = 170.0;
const LEFT: f64 = 26.0;
const TOP: f64 = 8.0;
const BOTTOM: f64 = 20.0;
/// Surface-coloured space between stacked segments.
const GAP: f64 = 2.0;

/// A round axis maximum whose half is also a whole number.
fn nice_max(max: u32) -> u32 {
    let mut scale = 1;
    loop {
        for base in [4, 10, 20] {
            if max <= base * scale {
                return base * scale;
            }
        }
        scale *= 10;
        if scale > 100_000 {
            return max;
        }
    }
}

/// A bar with rounded top corners and a square base.
fn bar(x: f64, y: f64, width: f64, height: f64, radius: f64) -> String {
    let r = radius.min(width / 2.0).min(height).max(0.0);
    format!(
        "M{x:.1} {base:.1}V{shoulder:.1}Q{x:.1} {y:.1} {a:.1} {y:.1}H{b:.1}Q{right:.1} {y:.1} {right:.1} {shoulder:.1}V{base:.1}Z",
        base = y + height,
        shoulder = y + r,
        a = x + r,
        b = x + width - r,
        right = x + width,
    )
}

struct Segment {
    class: &'static str,
    path: String,
}

struct Column {
    hit_x: f64,
    centre: f64,
    label: Option<String>,
    description: String,
    segments: Vec<Segment>,
}

/// Stacked columns: done, ongoing and not done per day or month.
#[component]
pub fn Columns(
    buckets: Vec<Bucket>,
    selected: Option<usize>,
    on_select: EventHandler<usize>,
) -> Element {
    let max = nice_max(buckets.iter().map(|b| b.tally.total()).max().unwrap_or(0));
    let plot_height = HEIGHT - TOP - BOTTOM;
    let slot = (WIDTH - LEFT) / buckets.len().max(1) as f64;
    let width = (slot * 0.7).min(22.0);
    let base = TOP + plot_height;
    let dense = buckets.len() > 12;

    let columns: Vec<Column> = buckets
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let hit_x = LEFT + slot * i as f64;
            let x = hit_x + (slot - width) / 2.0;
            let values =
                [("done", b.tally.done), ("ongoing", b.tally.ongoing), ("todo", b.tally.not_done)];
            let last = values.iter().rposition(|v| v.1 > 0);
            let mut bottom = base;
            let mut segments = Vec::new();
            for (n, (class, value)) in values.into_iter().enumerate() {
                if value == 0 {
                    continue;
                }
                let full = f64::from(value) / f64::from(max) * plot_height;
                let top = Some(n) == last;
                let height = if top { full } else { (full - GAP).max(0.5) };
                let path = bar(x, bottom - height, width, height, if top { 4.0 } else { 0.0 });
                segments.push(Segment { class, path });
                bottom -= full;
            }
            // A month has too many days to label each one.
            let label = (!dense || i == 0 || (i + 1) % 5 == 0).then(|| b.label.clone());
            Column {
                hit_x,
                centre: hit_x + slot / 2.0,
                label,
                description: format!("{}: {} of {} done", b.title, b.tally.done, b.tally.total()),
                segments,
            }
        })
        .collect();

    let ticks: Vec<(u32, f64)> = [0, max / 2, max]
        .into_iter()
        .map(|v| (v, base - f64::from(v) / f64::from(max) * plot_height))
        .collect();

    rsx! {
        svg { class: "chart", view_box: "0 0 {WIDTH} {HEIGHT}",
            for (value, y) in ticks {
                line { key: "{value}", class: "grid", x1: "{LEFT}", x2: "{WIDTH}", y1: "{y}", y2: "{y}" }
                text { class: "axis", x: "{LEFT - 5.0}", y: "{y + 3.0}", text_anchor: "end", "{value}" }
            }
            for (i, Column { hit_x, centre, label, description, segments }) in columns.into_iter().enumerate() {
                g {
                    key: "{i}",
                    role: "button",
                    "aria-label": "{description}",
                    onclick: move |_| on_select.call(i),
                    // The whole slot is tappable, not just the thin bar.
                    rect {
                        class: if selected == Some(i) { "hit on" } else { "hit" },
                        x: "{hit_x}",
                        y: "{TOP}",
                        width: "{slot}",
                        height: "{plot_height}",
                    }
                    for (n, segment) in segments.into_iter().enumerate() {
                        path { key: "{n}", class: "{segment.class}", d: "{segment.path}" }
                    }
                    if let Some(label) = label {
                        text { class: "axis", x: "{centre}", y: "{HEIGHT - 6.0}", text_anchor: "middle", "{label}" }
                    }
                }
            }
        }
    }
}

/// Share of each status, with the achieved percentage in the middle.
#[component]
pub fn Donut(tally: Tally) -> Element {
    // This radius makes the circumference 100, so lengths are percentages.
    const RADIUS: f64 = 15.9155;
    let total = f64::from(tally.total().max(1));
    let values = [("done", tally.done), ("ongoing", tally.ongoing), ("todo", tally.not_done)];
    let parts = values.iter().filter(|v| v.1 > 0).count();
    let gap = if parts > 1 { 0.8 } else { 0.0 };
    let mut start = 0.0;
    let arcs: Vec<(&str, f64, f64, f64)> = values
        .into_iter()
        .filter(|v| v.1 > 0)
        .map(|(class, value)| {
            let share = f64::from(value) / total * 100.0;
            let length = (share - gap).max(0.2);
            let arc = (class, length, 100.0 - length, -start);
            start += share;
            arc
        })
        .collect();
    let centre = tally.percent().unwrap_or(0);

    rsx! {
        div { class: "donut",
            svg { view_box: "0 0 42 42", role: "img", "aria-label": "{centre}% done",
                for (class, length, rest, offset) in arcs {
                    circle {
                        key: "{class}",
                        class: "arc {class}",
                        cx: "21",
                        cy: "21",
                        r: "{RADIUS}",
                        transform: "rotate(-90 21 21)",
                        stroke_dasharray: "{length} {rest}",
                        stroke_dashoffset: "{offset}",
                    }
                }
                text { class: "big", x: "21", y: "23.5", text_anchor: "middle", "{centre}%" }
            }
            ul {
                li { i { class: "key done" } "Done: {tally.done}" }
                li { i { class: "key ongoing" } "Ongoing: {tally.ongoing}" }
                li { i { class: "key todo" } "Not done: {tally.not_done}" }
            }
        }
    }
}

/// A month calendar shaded by the share of goals achieved each day.
#[component]
pub fn Heatmap(
    buckets: Vec<Bucket>,
    week_start: u8,
    selected: Option<usize>,
    on_select: EventHandler<usize>,
) -> Element {
    const DAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    let blanks = buckets.first().map_or(0, |b| (b.from.weekday() + 7 - week_start % 7) % 7);
    let headings: Vec<&str> = (0..7u8).map(|i| DAYS[usize::from((week_start + i) % 7)]).collect();
    let cells: Vec<(String, String, String)> = buckets
        .iter()
        .map(|b| {
            let percent = b.tally.percent();
            let level = match percent {
                None => "none",
                Some(0) => "l0",
                Some(1..=49) => "l1",
                Some(50..=99) => "l2",
                Some(_) => "l3",
            };
            let mark = percent.map_or_else(|| "–".to_owned(), |p| format!("{p}%"));
            (level.to_owned(), b.label.clone(), mark)
        })
        .collect();

    rsx! {
        div { class: "heatmap",
            for day in headings {
                span { key: "{day}", class: "heading", "{day}" }
            }
            for n in 0..blanks {
                span { key: "blank{n}" }
            }
            for (i, (level, day, mark)) in cells.into_iter().enumerate() {
                button {
                    key: "{day}",
                    class: if selected == Some(i) { "cell {level} on" } else { "cell {level}" },
                    onclick: move |_| on_select.call(i),
                    b { "{day}" }
                    small { "{mark}" }
                }
            }
        }
    }
}

/// Achievement percentage over recent periods. Periods without tasks leave gaps.
#[component]
pub fn TrendLine(points: Vec<(String, Option<u32>)>) -> Element {
    let count = points.len().max(1) as f64;
    let slot = (WIDTH - LEFT) / count;
    let plot_height = HEIGHT - TOP - BOTTOM;
    let height_of = |p: u32| TOP + plot_height * (1.0 - f64::from(p.min(100)) / 100.0);
    let placed: Vec<(f64, String, Option<(f64, u32)>)> = points
        .into_iter()
        .enumerate()
        .map(|(i, (label, value))| {
            let x = LEFT + slot * (i as f64 + 0.5);
            (x, label, value.map(|v| (height_of(v), v)))
        })
        .collect();
    let lines: Vec<(f64, f64, f64, f64)> = placed
        .windows(2)
        .filter_map(|w| match (w[0].2, w[1].2) {
            (Some(a), Some(b)) => Some((w[0].0, a.0, w[1].0, b.0)),
            _ => None,
        })
        .collect();
    let grid: Vec<(u32, f64)> = [0, 50, 100].into_iter().map(|v| (v, height_of(v))).collect();
    let latest = placed.iter().rposition(|p| p.2.is_some());

    rsx! {
        svg { class: "chart", view_box: "0 0 {WIDTH} {HEIGHT}",
            for (value, y) in grid {
                line { key: "g{value}", class: "grid", x1: "{LEFT}", x2: "{WIDTH}", y1: "{y}", y2: "{y}" }
                text { class: "axis", x: "{LEFT - 5.0}", y: "{y + 3.0}", text_anchor: "end", "{value}" }
            }
            for (i, (x1, y1, x2, y2)) in lines.into_iter().enumerate() {
                line { key: "l{i}", class: "trend", x1: "{x1}", y1: "{y1}", x2: "{x2}", y2: "{y2}" }
            }
            for (i, (x, label, point)) in placed.into_iter().enumerate() {
                g { key: "p{i}",
                    if let Some((y, value)) = point {
                        circle { class: "dot", cx: "{x}", cy: "{y}", r: "4" }
                        if Some(i) == latest {
                            text { class: "value", x: "{x}", y: "{(y - 8.0).max(9.0)}", text_anchor: "middle", "{value}%" }
                        }
                    }
                    text { class: "axis", x: "{x}", y: "{HEIGHT - 6.0}", text_anchor: "middle", "{label}" }
                }
            }
        }
    }
}

#[component]
pub fn CategoryBars(rows: Vec<(String, Tally)>) -> Element {
    rsx! {
        for (name, tally) in rows {
            div { key: "{name}", class: "category",
                div { class: "row",
                    span { "{name}" }
                    span { class: "muted", "{tally.done} of {tally.total()} · {tally.percent().unwrap_or(0)}%" }
                }
                div { class: "meter", div { style: "width: {tally.percent().unwrap_or(0)}%" } }
            }
        }
    }
}
