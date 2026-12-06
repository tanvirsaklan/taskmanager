use crate::domain::{
    date::Date,
    model::{Routine, Status, Task},
};
use crate::state::{Edit, State};
use dioxus::prelude::*;

/// A button showing a status; tapping it opens a list drawn in the page.
#[component]
pub fn StatusPick(status: Status, onpick: EventHandler<Status>) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        button { class: "pill s{status.tag()}", onclick: move |_| open.set(true), "{status.label()}" }
        if open() {
            div { class: "overlay",
                div { class: "panel",
                    h3 { "Status" }
                    for s in Status::ALL.iter().copied() {
                        button { class: if s == status { "option on" } else { "option" },
                            onclick: move |_| { open.set(false); onpick.call(s); },
                            "{s.label()}"
                        }
                    }
                    button { class: "option", onclick: move |_| open.set(false), "Cancel" }
                }
            }
        }
    }
}

#[component]
fn TaskRow(task: Task) -> Element {
    let mut st = use_context::<State>();
    let id = task.id;
    let late = task.status != Status::Done && task.deadline < (st.now)();
    let edit = task.clone();
    rsx! {
        tr { class: if late { "late" } else { "" },
            td {
                button { class: "title", onclick: move |_| st.editor.set(Some(Edit::Task(edit.clone()))),
                    strong { "{task.title}" }
                    small {
                        "{task.deadline.date.short()} {task.deadline.time_string()}"
                        if !task.category.is_empty() { " · {task.category}" }
                        if late { " · Overdue" }
                    }
                }
            }
            td {
                StatusPick { status: task.status,
                    onpick: move |s: Status| { let now = (st.now)(); st.apply(|d| d.set_task_status(id, s, now)); }
                }
            }
        }
    }
}

/// Tasks as a table: title and deadline, then status.
#[component]
pub fn TaskTable(tasks: Vec<Task>) -> Element {
    rsx! {
        table { class: "tbl",
            thead { tr { th { "Task" } th { "Status" } } }
            tbody { for t in tasks { TaskRow { key: "{t.id}", task: t } } }
        }
    }
}

#[component]
fn RoutineRow(routine: Routine, done: bool, date: Date) -> Element {
    let mut st = use_context::<State>();
    let id = routine.id;
    let edit = routine.clone();
    rsx! {
        tr {
            td { class: "narrow",
                button { class: if done { "tick on" } else { "tick" }, "aria-label": "Mark {routine.title} done", "aria-pressed": "{done}",
                    onclick: move |_| { let now = (st.now)(); st.apply(|d| d.set_routine_done(id, date, !done, now)); },
                    if done { "✓" }
                }
            }
            td {
                button { class: "title", onclick: move |_| st.editor.set(Some(Edit::Routine(edit.clone()))),
                    strong { "{routine.title}" }
                    small { "{routine.cadence.label()} · {routine.time_string()}" }
                }
            }
        }
    }
}

/// Today's routines as a table with a check box on each row.
#[component]
pub fn RoutineTable(items: Vec<(Routine, bool)>, date: Date) -> Element {
    rsx! {
        table { class: "tbl",
            thead { tr { th { "Done" } th { "Routine" } } }
            tbody { for (r, done) in items { RoutineRow { key: "{r.id}", routine: r, done: done, date: date } } }
        }
    }
}
