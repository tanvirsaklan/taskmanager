use super::components::{RoutineTable, TaskTable};
use crate::domain::{model::Cadence, query};
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn Home() -> Element {
    let mut st = use_context::<State>();
    let mut filter = use_signal(|| None::<Cadence>);
    let now = (st.now)();
    let data = st.data.read().clone();
    let routines = query::routines_today(&data, now.date, filter());
    let tasks = query::open_tasks(&data, now);
    let hello = match now.hour {
        0..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    };
    let missed = (st.missed)();
    let hidden = tasks.len().saturating_sub(40);
    rsx! {
        h1 { "{hello}, {data.settings.name}" }
        p { class: "muted", "{now.date.short()} {now.date.year}" }
        if !missed.is_empty() {
            section { class: "banner",
                strong { "{missed.len()} alerts came due while you were away" }
                for m in missed.iter().rev().take(10) { p { "{m.title}: {m.body}" } }
                button { onclick: move |_| st.missed.set(Vec::new()), "Dismiss" }
            }
        }
        h2 { "Routines" }
        div { class: "seg",
            for (value, name) in [(None, "All"), (Some(Cadence::Daily), "Daily"), (Some(Cadence::Weekly), "Weekly"), (Some(Cadence::Monthly), "Monthly")] {
                button { class: if filter() == value { "on" } else { "" }, onclick: move |_| filter.set(value), "{name}" }
            }
        }
        if routines.is_empty() {
            p { class: "muted box", "No Routines Today" }
        } else {
            RoutineTable { items: routines, date: now.date }
        }
        h2 { "Tasks" }
        if tasks.is_empty() {
            p { class: "muted box", "No open tasks. Completed and overdue tasks are on the Tasks page." }
        } else {
            TaskTable { tasks: tasks.into_iter().take(40).collect::<Vec<_>>() }
            if hidden > 0 { p { class: "muted", "{hidden} more are on the Tasks page." } }
        }
    }
}
