//! Weekly, monthly and yearly goal achievement.

use dioxus::prelude::*;
use taskcore::stats::{buckets, by_category, streak, trend, Period, Tally};
use taskcore::Date;

use super::charts::{CategoryBars, Columns, Donut, Heatmap, TrendLine};
use super::components::{Segmented, TaskCard};
use crate::state::State;

const PERIODS: [Period; 3] = [Period::Week, Period::Month, Period::Year];

fn shown(percent: Option<u32>) -> String {
    percent.map_or_else(|| "–".to_owned(), |p| format!("{p}%"))
}

#[component]
pub fn Insights() -> Element {
    let state = use_context::<State>();
    let mut period = use_signal(|| Period::Week);
    // `None` follows today.
    let mut anchor = use_signal(|| None::<Date>);
    let mut selected = use_signal(|| None::<usize>);
    let mut as_table = use_signal(|| false);

    let now = (state.now)();
    let p = period();
    let at = anchor().unwrap_or(now.date);
    let data = state.data.read();
    let week_start = data.settings.week_start;
    let parts = buckets(&data, p, at, week_start);
    let (from, to) = p.range(at, week_start);
    let total = parts.iter().fold(Tally::default(), |mut sum, b| {
        sum.done += b.tally.done;
        sum.ongoing += b.tally.ongoing;
        sum.not_done += b.tally.not_done;
        sum.on_time += b.tally.on_time;
        sum
    });
    let history: Vec<(String, Option<u32>)> =
        trend(&data, p, at, week_start, if p == Period::Year { 5 } else { 8 })
            .into_iter()
            .map(|(label, tally)| (label, tally.percent()))
            .collect();
    let categories = by_category(&data, from, to);
    let run = streak(&data, now);
    let picked = selected().and_then(|i| parts.get(i).cloned());
    // Single days list their tasks, so results can be traced back.
    let picked_tasks = picked
        .as_ref()
        .filter(|b| b.from == b.to)
        .map(|b| data.occurrences(b.from, b.to))
        .unwrap_or_default();
    drop(data);

    let title = p.title(at, week_start);
    let percent = shown(total.percent());
    let on_time = shown(total.on_time_percent());
    let unit = match p {
        Period::Week => "week",
        Period::Month => "month",
        Period::Year => "year",
    };
    let mut step = move |n: i64| {
        anchor.set(Some(p.shift(at, n)));
        selected.set(None);
    };

    rsx! {
        header { h1 { "Insights" } }
        Segmented {
            options: vec!["Week".to_owned(), "Month".to_owned(), "Year".to_owned()],
            selected: PERIODS.iter().position(|x| *x == p).unwrap_or(0),
            on_select: move |i: usize| {
                period.set(PERIODS[i]);
                selected.set(None);
            },
        }
        div { class: "row pager",
            button { class: "button", aria_label: "Previous {unit}", onclick: move |_| step(-1), "‹" }
            button {
                class: "link",
                onclick: move |_| {
                    anchor.set(None);
                    selected.set(None);
                },
                strong { "{title}" }
            }
            button { class: "button", aria_label: "Next {unit}", onclick: move |_| step(1), "›" }
        }
        div { class: "tiles",
            div { class: "card tile", span { class: "muted", "Achieved" } b { "{percent}" } }
            div { class: "card tile", span { class: "muted", "Goals done" } b { "{total.done}/{total.total()}" } }
            div { class: "card tile", span { class: "muted", "Done on time" } b { "{on_time}" } }
            div { class: "card tile", span { class: "muted", "Current streak" } b { "{run} d" } }
        }

        if total.total() == 0 {
            div { class: "empty", p { "No tasks are due in this {unit}." } }
        } else {
            div { class: "card",
                div { class: "row",
                    strong { "Progress" }
                    button { class: "link", onclick: move |_| as_table.toggle(),
                        if as_table() { "Show chart" } else { "Show table" }
                    }
                }
                Legend {}
                if as_table() {
                    table {
                        thead { tr { th { "When" } th { "Done" } th { "Ongoing" } th { "Not done" } } }
                        tbody {
                            for b in parts.iter() {
                                tr { key: "{b.from}",
                                    td { "{b.title}" }
                                    td { "{b.tally.done}" }
                                    td { "{b.tally.ongoing}" }
                                    td { "{b.tally.not_done}" }
                                }
                            }
                        }
                    }
                } else {
                    Columns {
                        buckets: parts.clone(),
                        selected: selected(),
                        on_select: move |i: usize| selected.set(Some(i)),
                    }
                    if let Some(b) = picked.as_ref() {
                        p { class: "detail",
                            strong { "{b.title}: " }
                            "{b.tally.done} done, {b.tally.ongoing} ongoing, {b.tally.not_done} not done"
                        }
                    } else {
                        p { class: "muted detail", "Tap a column for details." }
                    }
                }
            }
            if p == Period::Month {
                div { class: "card",
                    strong { "Calendar" }
                    p { class: "muted", "Stronger colour means more goals achieved. A dash means nothing was due." }
                    Heatmap {
                        buckets: parts.clone(),
                        week_start,
                        selected: selected(),
                        on_select: move |i: usize| selected.set(Some(i)),
                    }
                }
            }
            if !picked_tasks.is_empty() {
                section {
                    h2 { "Tasks on this day" }
                    for item in picked_tasks {
                        TaskCard { key: "{item.task_id}-{item.due.date}", occurrence: item }
                    }
                }
            }
            div { class: "card",
                strong { "Status share" }
                Donut { tally: total }
            }
        }
        div { class: "card",
            strong { "Achievement trend" }
            p { class: "muted", "Percent of goals done, by {unit}" }
            TrendLine { points: history }
        }
        if !categories.is_empty() {
            div { class: "card",
                strong { "By category" }
                CategoryBars { rows: categories }
            }
        }
    }
}

#[component]
pub fn Legend() -> Element {
    rsx! {
        div { class: "legend",
            span { i { class: "key done" } "Done" }
            span { i { class: "key ongoing" } "Ongoing" }
            span { i { class: "key todo" } "Not done" }
        }
    }
}
