use super::charts::{Columns, Donut, Heatmap, Legend, Trend};
use crate::domain::{
    query,
    stats::{self, Period, Subject},
};
use crate::state::State;
use dioxus::prelude::*;

/// Charts for tasks and for routines, one subject at a time.
#[component]
pub fn Insights() -> Element {
    let st = use_context::<State>();
    let mut subject = use_signal(|| Subject::Tasks);
    let mut period = use_signal(|| Period::Week);
    let mut anchor = use_signal(|| (st.now)().date);
    let mut picked = use_signal(|| None::<usize>);
    let mut table = use_signal(|| false);
    let data = st.data.read().clone();
    let now = (st.now)();
    let today = now.date;
    let (s, p) = (subject(), period());
    let (from, to) = stats::range(p, anchor(), data.settings.week_start);
    let total = stats::tally(&data, s, from, to, today);
    let buckets = stats::buckets(&data, s, p, anchor(), today);
    let title = match p {
        Period::Week => format!("{} to {}", from.short(), to.short()),
        Period::Month => format!("{} {}", from.month_name(), from.year),
        Period::Year => from.year.to_string(),
    };
    let achieved = total.percent().map_or("–".to_string(), |v| format!("{v}%"));
    let (unit, last_tile) = match s {
        Subject::Tasks => (
            "tasks",
            (query::overdue_count(&data, now).to_string(), "overdue now"),
        ),
        Subject::Routines => (
            "check-ins",
            (stats::best_streak(&data, today).to_string(), "best streak"),
        ),
    };
    let detail = picked().and_then(|i| buckets.get(i)).map(|b| {
        format!(
            "{}: {} done, {} on-going, {} not done",
            b.detail, b.tally.done, b.tally.ongoing, b.tally.not_done
        )
    });
    let categories = stats::by_category(&data, from, to, today);
    let rows = stats::routine_rows(&data, from, to, today);
    rsx! {
        h1 { "Insights" }
        div { class: "seg",
            for (value, name) in [(Subject::Tasks, "Tasks"), (Subject::Routines, "Routines")] {
                button { class: if s == value { "on" } else { "" }, onclick: move |_| { subject.set(value); picked.set(None) }, "{name}" }
            }
        }
        div { class: "seg",
            for (value, name) in [(Period::Week, "Week"), (Period::Month, "Month"), (Period::Year, "Year")] {
                button { class: if p == value { "on" } else { "" }, onclick: move |_| { period.set(value); picked.set(None) }, "{name}" }
            }
        }
        div { class: "row",
            button { "aria-label": "Previous", onclick: move |_| { anchor.set(stats::shift(p, anchor(), -1)); picked.set(None) }, "‹" }
            strong { "{title}" }
            button { "aria-label": "Next", onclick: move |_| { anchor.set(stats::shift(p, anchor(), 1)); picked.set(None) }, "›" }
        }
        div { class: "tiles",
            div { b { "{achieved}" } "achieved" }
            div { b { "{total.done}/{total.total()}" } "{unit} done" }
            div { b { "{total.on_time}" } "done on time" }
            div { b { "{last_tile.0}" } "{last_tile.1}" }
        }
        h2 { "By status" }
        Legend { ongoing: s == Subject::Tasks }
        Columns { buckets: buckets.clone(), onpick: move |i: usize| picked.set(Some(i)) }
        if let Some(d) = detail { p { class: "banner", "{d}" } }
        if p == Period::Month {
            h2 { "Calendar" }
            Heatmap { buckets: buckets.clone(), week_start: data.settings.week_start, onpick: move |i: usize| picked.set(Some(i)) }
        }
        h2 { "Share" }
        Donut { tally: total }
        h2 { "Trend" }
        Trend { buckets: buckets.clone() }
        if s == Subject::Tasks {
            h2 { "Categories" }
            if categories.is_empty() { p { class: "muted", "No tasks due in this period." } }
            for (name, t) in categories.iter() {
                p { "{name}: {t.done} of {t.total()} done" }
                div { class: "bar", div { style: "width: {t.percent().unwrap_or(0)}%" } }
            }
        } else {
            h2 { "Each routine" }
            if rows.is_empty() { p { class: "muted", "No active routines were scheduled in this period." } }
            for (name, t, run) in rows.iter() {
                p { "{name}: {t.done} of {t.total()} done · {run} in a row" }
                div { class: "bar", div { style: "width: {t.percent().unwrap_or(0)}%" } }
            }
        }
        button { class: "option", onclick: move |_| table.toggle(), if table() { "Hide table" } else { "Show table" } }
        if table() {
            table {
                tr { th { "When" } th { "Done" } th { "On-going" } th { "Not done" } th { "%" } }
                for b in buckets.iter() {
                    tr { td { "{b.detail}" } td { "{b.tally.done}" } td { "{b.tally.ongoing}" } td { "{b.tally.not_done}" }
                         td { {b.tally.percent().map_or("–".to_string(), |v| v.to_string())} } }
                }
            }
        }
    }
}
