use super::pickers::{Choice, DateField, TimeField};
use crate::domain::{date::Date, model::*};
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn RoutineEditor(initial: Routine) -> Element {
    let mut st = use_context::<State>();
    let mut r = use_signal(|| initial.clone());
    let mut confirm = use_signal(|| false);
    let v = r();
    let id = v.id;
    let save = move |_: MouseEvent| {
        let mut routine = r();
        routine.title = routine.title.trim().to_string();
        if st.apply(|d| {
            if routine.id == 0 {
                d.add_routine(routine).map(|_| ())
            } else {
                d.edit_routine(routine)
            }
        }) {
            st.editor.set(None);
        }
    };
    let week_on: Vec<bool> = (0..7).map(|i| (v.weekdays >> i) & 1 == 1).collect();
    let month_on: Vec<bool> = (0..31).map(|i| (v.month_days >> i) & 1 == 1).collect();
    let time_label = match v.cadence {
        Cadence::Daily => "Remind me every day at",
        Cadence::Weekly => "Remind me on these days at",
        Cadence::Monthly => "Remind me on these dates at",
    };
    rsx! {
        div { class: "sheet",
            div { class: "row",
                h2 { if id == 0 { "New routine" } else { "Edit routine" } }
                button { onclick: move |_| st.editor.set(None), "Close" }
            }
            label { class: "field", span { "Title" }
                input { class: "input", value: "{v.title}", maxlength: "{MAX_TITLE}", oninput: move |e| r.write().title = e.value() }
            }
            Choice { label: "Repeats", options: Cadence::ALL.iter().map(|c| c.label().to_string()).collect::<Vec<_>>(), selected: v.cadence.tag() as usize,
                onpick: move |i: usize| r.write().cadence = Cadence::ALL[i] }
            if v.cadence == Cadence::Weekly {
                p { class: "muted", "Every week on" }
                div { class: "cal",
                    for i in 0..7u32 {
                        button { class: if week_on[i as usize] { "on" } else { "" }, "aria-pressed": "{week_on[i as usize]}",
                            onclick: move |_| r.write().weekdays ^= 1u8 << i, "{WEEKDAYS[i as usize]}" }
                    }
                }
            }
            if v.cadence == Cadence::Monthly {
                p { class: "muted", "Every month on these dates. A date past the end of a short month uses its last day." }
                div { class: "cal",
                    for day in 1..=31u32 {
                        button { class: if month_on[(day - 1) as usize] { "on" } else { "" }, "aria-pressed": "{month_on[(day - 1) as usize]}",
                            onclick: move |_| r.write().month_days ^= 1u32 << (day - 1), "{day}" }
                    }
                }
            }
            TimeField { label: time_label.to_string(), hour: v.hour, minute: v.minute,
                onpick: move |(h, m): (u32, u32)| { let mut w = r.write(); w.hour = h; w.minute = m; } }
            DateField { label: "Starts on", value: v.start, onpick: move |d: Date| r.write().start = d }
            label { class: "check",
                input { r#type: "checkbox", checked: v.active, onchange: move |e| r.write().active = e.checked() }
                "Active"
            }
            label { class: "field", span { "Notes" }
                textarea { class: "input", rows: "4", value: "{v.notes}", maxlength: "{MAX_NOTES}", oninput: move |e| r.write().notes = e.value() }
            }
            button { class: "option primary", onclick: save, "Save" }
            if id != 0 {
                button { class: "option danger",
                    onclick: move |_| if confirm() { if st.apply(|d| { d.delete_routine(id); Ok(()) }) { st.editor.set(None); } } else { confirm.set(true) },
                    if confirm() { "Tap again to delete for good" } else { "Delete routine" }
                }
            }
        }
    }
}
