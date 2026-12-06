use super::pickers::{Choice, DateField, TimeField};
use crate::domain::{
    date::{Date, DateTime},
    model::*,
};
use crate::state::State;
use dioxus::prelude::*;

const PRESETS: [(&str, i64); 4] = [
    ("At deadline", 0),
    ("10 min before", 10),
    ("1 hour before", 60),
    ("1 day before", 1440),
];

/// Task editor: one deadline and one reminder date and time.
#[component]
pub fn Editor(initial: Task) -> Element {
    let mut st = use_context::<State>();
    let mut t = use_signal(|| initial.clone());
    let mut confirm = use_signal(|| false);
    let task = t();
    let id = task.id;
    let due = task.deadline;
    // Moving the deadline moves the reminder by the same amount.
    let mut set_deadline = move |new: DateTime| {
        let mut w = t.write();
        let delta = new.to_minutes() - w.deadline.to_minutes();
        if let Some(rem) = w.reminder.and_then(|r| r.add_minutes(delta)) {
            w.reminder = Some(rem);
        }
        w.deadline = new;
    };
    let mut set_reminder = move |at: DateTime| t.write().reminder = Some(at);
    let warn = task.reminder.and_then(|r| {
        if r > due {
            Some("The reminder is after the deadline.")
        } else if r < (st.now)() && task.status != Status::Done {
            Some("This reminder time is already past.")
        } else {
            None
        }
    });
    let save = move |_: MouseEvent| {
        let mut task = t();
        task.title = task.title.trim().to_string();
        task.category = task.category.trim().to_string();
        if st.apply(|d| {
            if task.id == 0 {
                d.add_task(task).map(|_| ())
            } else {
                d.edit_task(task)
            }
        }) {
            st.editor.set(None);
        }
    };
    rsx! {
        div { class: "sheet",
            div { class: "row",
                h2 { if id == 0 { "New task" } else { "Edit task" } }
                button { onclick: move |_| st.editor.set(None), "Close" }
            }
            label { class: "field", span { "Title" }
                input { class: "input", value: "{task.title}", maxlength: "{MAX_TITLE}", oninput: move |e| t.write().title = e.value() }
            }
            DateField { label: "Deadline date", value: due.date, onpick: move |d: Date| set_deadline(DateTime { date: d, ..due }) }
            TimeField { label: "Deadline time", hour: due.hour, minute: due.minute,
                onpick: move |(hour, minute): (u32, u32)| set_deadline(DateTime { hour, minute, ..due }) }
            label { class: "check",
                input { r#type: "checkbox", checked: task.reminder.is_some(),
                    onchange: move |e| { let on = e.checked(); let d = t.peek().deadline; t.write().reminder = if on { d.add_minutes(-60).or(Some(d)) } else { None }; } }
                "Remind me"
            }
            if let Some(r) = task.reminder {
                DateField { label: "Reminder date", value: r.date, onpick: move |d: Date| set_reminder(DateTime { date: d, ..r }) }
                TimeField { label: "Reminder time", hour: r.hour, minute: r.minute,
                    onpick: move |(hour, minute): (u32, u32)| set_reminder(DateTime { hour, minute, ..r }) }
                div { class: "seg",
                    for (name, lead) in PRESETS {
                        button { onclick: move |_| { let d = t.peek().deadline; t.write().reminder = d.add_minutes(-lead); }, "{name}" }
                    }
                }
                if let Some(w) = warn { p { class: "warn", "{w}" } }
            }
            Choice { label: "Priority", options: Priority::ALL.iter().map(|p| p.label().to_string()).collect::<Vec<_>>(), selected: task.priority.tag() as usize,
                onpick: move |i: usize| t.write().priority = Priority::ALL[i] }
            label { class: "field", span { "Category" }
                input { class: "input", value: "{task.category}", maxlength: "{MAX_CATEGORY}", oninput: move |e| t.write().category = e.value() }
            }
            label { class: "field", span { "Notes" }
                textarea { class: "input", rows: "4", value: "{task.notes}", maxlength: "{MAX_NOTES}", oninput: move |e| t.write().notes = e.value() }
            }
            button { class: "option primary", onclick: save, "Save" }
            if id != 0 {
                button { class: "option danger",
                    onclick: move |_| if confirm() { if st.apply(|d| { d.delete_task(id); Ok(()) }) { st.editor.set(None); } } else { confirm.set(true) },
                    if confirm() { "Tap again to delete for good" } else { "Delete task" }
                }
            }
        }
    }
}
