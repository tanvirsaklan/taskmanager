//! Pieces shared between screens.

use std::time::Duration;

use dioxus::prelude::*;
use taskcore::{Date, DateTime, Occurrence, Priority, Repeat, Status};

use crate::state::State;

/// "Today 17:00", "Tomorrow 09:00", "Thu 3 Dec 09:00".
pub fn when(due: DateTime, today: Date) -> String {
    let day = match due.date.to_days() - today.to_days() {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        -1 => "Yesterday".to_owned(),
        _ if due.date.year() != today.year() => {
            format!("{} {}", due.date.short(), due.date.year())
        }
        _ => due.date.short(),
    };
    format!("{day} {}", due.time_string())
}

#[component]
pub fn TaskCard(occurrence: Occurrence) -> Element {
    let state = use_context::<State>();
    let now = (state.now)();
    let id = occurrence.task_id;
    let info = state.data.read().task(id).map(|t| {
        (t.title.clone(), t.category.clone(), t.priority, t.repeat, t.remind_before.is_some())
    });
    let Some((title, category, priority, repeat, reminds)) = info else {
        return rsx! {};
    };
    let overdue = occurrence.is_overdue(now);
    let due = when(occurrence.due, now.date);
    let date = occurrence.due.date;
    let done = occurrence.is_done();

    rsx! {
        article { class: if done { "card task done" } else { "card task" },
            button {
                class: "task-main",
                onclick: move |_| {
                    let mut editor = state.editor;
                    editor.set(Some(Some(id)));
                },
                span { class: "task-title", "{title}" }
                span { class: "task-meta",
                    if overdue {
                        span { class: "chip bad", "⚠ Overdue" }
                    }
                    span { "{due}" }
                    if repeat != Repeat::Never {
                        span { class: "chip", "↻ {repeat.label()}" }
                    }
                    if reminds {
                        span { class: "chip", "Reminder" }
                    }
                    if priority != Priority::Normal {
                        span { class: "chip", "{priority.label()} priority" }
                    }
                    if !category.is_empty() {
                        span { class: "chip", "{category}" }
                    }
                }
            }
            div { class: "segmented status", role: "group", aria_label: "Status",
                for status in Status::ALL.iter().copied() {
                    button {
                        key: "{status.tag()}",
                        class: if occurrence.status == status { "on s{status.tag()}" } else { "" },
                        aria_pressed: occurrence.status == status,
                        onclick: move |_| {
                            let now = *state.now.peek();
                            state.change(|data| data.set_status(id, date, status, now));
                        },
                        "{status.label()}"
                    }
                }
            }
        }
    }
}

/// A row of mutually exclusive buttons.
#[component]
pub fn Segmented(options: Vec<String>, selected: usize, on_select: EventHandler<usize>) -> Element {
    rsx! {
        div { class: "segmented", role: "group",
            for (index, label) in options.into_iter().enumerate() {
                button {
                    key: "{index}",
                    r#type: "button",
                    class: if index == selected { "on" } else { "" },
                    aria_pressed: index == selected,
                    onclick: move |_| on_select.call(index),
                    "{label}"
                }
            }
        }
    }
}

#[component]
pub fn Toast() -> Element {
    let state = use_context::<State>();
    use_effect(move || {
        let Some((id, _)) = (state.toast)() else { return };
        // Id 0 is a start-up warning about saved data: it stays until tapped.
        if id == 0 {
            return;
        }
        spawn(async move {
            tokio::time::sleep(Duration::from_secs(6)).await;
            let latest = state.toast.peek().as_ref().map(|t| t.0);
            if latest == Some(id) {
                let mut toast = state.toast;
                toast.set(None);
            }
        });
    });
    let message = (state.toast)().map(|t| t.1);
    rsx! {
        if let Some(message) = message {
            button {
                class: "toast",
                role: "status",
                onclick: move |_| {
                    let mut toast = state.toast;
                    toast.set(None);
                },
                "{message}"
            }
        }
    }
}
