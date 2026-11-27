use dioxus::prelude::*;
use taskcore::query::agenda;
use taskcore::stats::Tally;
use taskcore::Occurrence;

use super::components::TaskCard;
use crate::state::State;

#[component]
pub fn Today() -> Element {
    let state = use_context::<State>();
    let now = (state.now)();
    let lists = agenda(&state.data.read(), now);
    let name = state.data.read().settings.name.clone();
    let greeting = match now.hour() {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    };
    let heading = if name.is_empty() { greeting.to_owned() } else { format!("{greeting}, {name}") };
    // Everything due today, including what has already been missed.
    let today = Tally::of(&state.data.read().occurrences(now.date, now.date));
    let percent = today.percent().unwrap_or(0);
    let empty = lists.overdue.is_empty() && lists.today.is_empty() && lists.upcoming.is_empty();
    let date = format!("{} {}", now.date.short(), now.date.year());

    rsx! {
        header {
            p { class: "muted", "{date}" }
            h1 { "{heading}" }
        }
        if today.total() > 0 {
            div { class: "card",
                div { class: "row",
                    strong { "Today's goals" }
                    span { "{today.done} of {today.total()} done" }
                }
                div { class: "meter", div { style: "width: {percent}%" } }
            }
        }
        Section { title: "Overdue", items: lists.overdue }
        Section { title: "Today", items: lists.today }
        Section { title: "Next 7 days", items: lists.upcoming }
        if empty {
            div { class: "empty",
                p { "Nothing due in the coming week." }
                p { class: "muted", "Tap + to add a task." }
            }
        }
    }
}

#[component]
fn Section(title: &'static str, items: Vec<Occurrence>) -> Element {
    // Long weeks of daily tasks stay manageable.
    const PAGE: usize = 30;
    let mut shown = use_signal(|| PAGE);
    let total = items.len();
    rsx! {
        if total > 0 {
            section {
                h2 { "{title} " span { class: "count", "{total}" } }
                for item in items.into_iter().take(shown()) {
                    TaskCard { key: "{item.task_id}-{item.due.date}", occurrence: item }
                }
                if total > shown() {
                    button { class: "button", onclick: move |_| shown += PAGE, "Show more" }
                }
            }
        }
    }
}
