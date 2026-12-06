use crate::domain::{
    model::{Cadence, Routine},
    query,
    routine::streak,
};
use crate::state::{Edit, State};
use dioxus::prelude::*;

#[component]
pub fn Routines() -> Element {
    let mut st = use_context::<State>();
    let mut kind = use_signal(|| Cadence::Daily);
    let k = kind();
    let list = query::routines_of(&st.data.read(), k);
    let (active, inactive): (Vec<Routine>, Vec<Routine>) = list.into_iter().partition(|r| r.active);
    rsx! {
        h1 { "Routines" }
        div { class: "seg",
            for value in Cadence::ALL.iter().copied() {
                button { class: if k == value { "on" } else { "" }, onclick: move |_| kind.set(value), "{value.label()}" }
            }
        }
        button { class: "option primary",
            onclick: move |_| {
                let mut r = Routine::blank((st.now)());
                r.cadence = kind();
                st.editor.set(Some(Edit::Routine(r)));
            },
            "Add {k.label()} routine"
        }
        h2 { "Active ({active.len()})" }
        if active.is_empty() { p { class: "muted box", "No active {k.label()} routines." } }
        for r in active { RoutineCard { key: "{r.id}", routine: r } }
        h2 { "Inactive ({inactive.len()})" }
        if inactive.is_empty() { p { class: "muted box", "No inactive {k.label()} routines." } }
        for r in inactive { RoutineCard { key: "{r.id}", routine: r } }
    }
}

#[component]
fn RoutineCard(routine: Routine) -> Element {
    let mut st = use_context::<State>();
    let id = routine.id;
    let run = streak(&routine, (st.now)().date);
    let edit = routine.clone();
    rsx! {
        section { class: if routine.active { "box" } else { "box dim" },
            button { class: "title", onclick: move |_| st.editor.set(Some(Edit::Routine(edit.clone()))),
                strong { "{routine.title}" }
                small { "{routine.summary()}" }
            }
            div { class: "row",
                small { class: "muted", "{run} in a row" }
                button { class: if routine.active { "pill live" } else { "pill" },
                    "aria-pressed": "{routine.active}",
                    onclick: move |_| {
                        st.apply(|d| {
                            let mut r = d.routine(id).cloned().ok_or(crate::domain::model::TaskError::Missing)?;
                            r.active = !r.active;
                            d.edit_routine(r)
                        });
                    },
                    if routine.active { "Active" } else { "Inactive" }
                }
            }
        }
    }
}
