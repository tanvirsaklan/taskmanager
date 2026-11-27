//! Creating and editing a task.

use dioxus::prelude::*;
use taskcore::{DateTime, Priority, Repeat, TaskDraft};

use super::components::Segmented;
use super::pickers::{DateField, TimeField};
use crate::state::State;

/// Raw field values, exactly as typed.
#[derive(Clone, PartialEq)]
struct Form {
    title: String,
    notes: String,
    category: String,
    priority: Priority,
    repeat: Repeat,
    date: String,
    time: String,
    remind: bool,
    remind_date: String,
    remind_time: String,
}

impl Form {
    fn new(state: State, task_id: Option<u64>) -> Form {
        let data = state.data.peek();
        let now = *state.now.peek();
        let existing = task_id.and_then(|id| data.task(id));
        // New tasks default to the next full hour, reminding an hour earlier.
        let deadline =
            existing.map_or_else(|| now.add_minutes(120 - i64::from(now.minute())), |t| t.deadline);
        let before = existing.map_or(Some(60), |t| t.remind_before);
        let reminder = deadline.add_minutes(-i64::from(before.unwrap_or(60)));
        Form {
            title: existing.map(|t| t.title.clone()).unwrap_or_default(),
            notes: existing.map(|t| t.notes.clone()).unwrap_or_default(),
            category: existing.map(|t| t.category.clone()).unwrap_or_default(),
            priority: existing.map(|t| t.priority).unwrap_or_default(),
            repeat: existing.map(|t| t.repeat).unwrap_or_default(),
            date: deadline.date.to_string(),
            time: deadline.time_string(),
            remind: before.is_some(),
            remind_date: reminder.date.to_string(),
            remind_time: reminder.time_string(),
        }
    }

    fn deadline(&self) -> Option<DateTime> {
        DateTime::parse(&self.date, &self.time)
    }

    fn set_reminder(&mut self, at: DateTime) {
        self.remind_date = at.date.to_string();
        self.remind_time = at.time_string();
    }

    /// Moving the deadline moves the reminder with it.
    fn set_deadline(&mut self, date: String, time: String) {
        let lead = self
            .deadline()
            .zip(DateTime::parse(&self.remind_date, &self.remind_time))
            .map(|(due, at)| due.to_minutes() - at.to_minutes());
        self.date = date;
        self.time = time;
        if let (Some(lead), Some(due)) = (lead, self.deadline()) {
            self.set_reminder(due.add_minutes(-lead));
        }
    }

    fn draft(&self) -> Result<TaskDraft, &'static str> {
        let deadline = self.deadline().ok_or("Choose a valid deadline date and time.")?;
        let reminder = if self.remind {
            Some(
                DateTime::parse(&self.remind_date, &self.remind_time)
                    .ok_or("Choose a valid reminder date and time.")?,
            )
        } else {
            None
        };
        Ok(TaskDraft {
            title: self.title.clone(),
            notes: self.notes.clone(),
            category: self.category.clone(),
            priority: self.priority,
            repeat: self.repeat,
            deadline,
            reminder,
        })
    }
}

const PRESETS: [(&str, i64); 4] =
    [("At deadline", 0), ("10 min before", 10), ("1 hour before", 60), ("1 day before", 1440)];

#[component]
pub fn Editor(task_id: Option<u64>) -> Element {
    let state = use_context::<State>();
    let mut form = use_signal(|| Form::new(state, task_id));
    let mut confirm_delete = use_signal(|| false);
    let f = form.read().clone();
    let categories = state.data.read().categories();
    let deadline_label =
        if f.repeat == Repeat::Never { "Deadline date" } else { "First deadline" }.to_owned();

    let close = move || {
        let mut editor = state.editor;
        editor.set(None);
    };
    let save = move |_: MouseEvent| {
        let draft = match form.peek().draft() {
            Ok(draft) => draft,
            Err(message) => return state.say(message),
        };
        let now = *state.now.peek();
        let saved = state.change(|data| match task_id {
            Some(id) => data.update_task(id, &draft, now),
            None => data.add_task(&draft, now).map(drop),
        });
        if saved.is_some() {
            let missed =
                draft.repeat == Repeat::Never && draft.reminder.is_some_and(|at| at <= now);
            if missed {
                state.say("Saved. The reminder time has passed, so it will not alert.");
            }
            if draft.reminder.is_some() {
                state.ensure_permission();
            }
            close();
        }
    };

    rsx! {
        div { class: "sheet", role: "dialog",
            header { class: "row",
                button { class: "link", onclick: move |_| close(), "Cancel" }
                strong { if task_id.is_some() { "Edit task" } else { "New task" } }
                button { class: "button primary", onclick: save, "Save" }
            }
            label { "Title"
                input {
                    r#type: "text",
                    maxlength: "200",
                    placeholder: "What needs to be done?",
                    value: "{f.title}",
                    oninput: move |e| form.write().title = e.value(),
                }
            }
            div { class: "pair",
                DateField {
                    label: deadline_label,
                    value: f.date.clone(),
                    on_change: move |date: String| {
                        let time = form.peek().time.clone();
                        form.write().set_deadline(date, time);
                    },
                }
                TimeField {
                    label: "Time",
                    value: f.time.clone(),
                    on_change: move |time: String| {
                        let date = form.peek().date.clone();
                        form.write().set_deadline(date, time);
                    },
                }
            }
            div { class: "field", span { "Repeat" }
                Segmented {
                    options: Repeat::ALL.iter().map(|r| r.label().to_owned()).collect::<Vec<_>>(),
                    selected: usize::from(f.repeat.tag()),
                    on_select: move |i: usize| form.write().repeat = Repeat::ALL[i],
                }
            }
            if task_id.is_some() && f.repeat != Repeat::Never {
                p { class: "muted", "Schedule changes apply from today. Past history is kept." }
            }
            label { class: "check",
                input {
                    r#type: "checkbox",
                    checked: f.remind,
                    onchange: move |e| form.write().remind = e.checked(),
                }
                "Remind me"
            }
            if f.remind {
                div { class: "pair",
                    DateField {
                        label: "Reminder date",
                        value: f.remind_date.clone(),
                        on_change: move |date: String| form.write().remind_date = date,
                    }
                    TimeField {
                        label: "Time",
                        value: f.remind_time.clone(),
                        on_change: move |time: String| form.write().remind_time = time,
                    }
                }
                div { class: "chips",
                    for (label, minutes) in PRESETS {
                        button {
                            key: "{minutes}",
                            class: "chip",
                            onclick: move |_| {
                                let due = form.peek().deadline();
                                if let Some(due) = due {
                                    form.write().set_reminder(due.add_minutes(-minutes));
                                }
                            },
                            "{label}"
                        }
                    }
                }
                if f.repeat != Repeat::Never {
                    p { class: "muted", "Each repeat is reminded the same time ahead of its deadline." }
                }
            }
            div { class: "field", span { "Priority" }
                Segmented {
                    options: Priority::ALL.iter().map(|p| p.label().to_owned()).collect::<Vec<_>>(),
                    selected: usize::from(f.priority.tag()),
                    on_select: move |i: usize| form.write().priority = Priority::ALL[i],
                }
            }
            label { "Category"
                input {
                    r#type: "text",
                    maxlength: "40",
                    placeholder: "e.g. Work, Health",
                    value: "{f.category}",
                    oninput: move |e| form.write().category = e.value(),
                }
            }
            if !categories.is_empty() {
                div { class: "chips",
                    for c in categories {
                        button {
                            key: "{c}",
                            class: "chip",
                            onclick: {
                                let c = c.clone();
                                move |_| form.write().category = c.clone()
                            },
                            "{c}"
                        }
                    }
                }
            }
            label { "Notes"
                textarea {
                    rows: "4",
                    maxlength: "5000",
                    value: "{f.notes}",
                    oninput: move |e| form.write().notes = e.value(),
                }
            }
            if let Some(id) = task_id {
                if confirm_delete() {
                    p { "Delete this task and all its history?" }
                    div { class: "pair",
                        button { class: "button", onclick: move |_| confirm_delete.set(false), "Keep it" }
                        button {
                            class: "button danger",
                            onclick: move |_| {
                                if state.change(|data| data.delete_task(id)).is_some() {
                                    close();
                                }
                            },
                            "Delete"
                        }
                    }
                } else {
                    button {
                        class: "button danger",
                        onclick: move |_| confirm_delete.set(true),
                        "Delete task"
                    }
                }
            }
        }
    }
}
