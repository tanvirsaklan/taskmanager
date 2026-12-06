//! Pickers drawn in the page. Native date, time and select popups froze the app.
use crate::domain::date::{days_in_month, Date, MAX_YEAR, MIN_YEAR};
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn Choice(
    label: String,
    options: Vec<String>,
    selected: usize,
    onpick: EventHandler<usize>,
) -> Element {
    let mut open = use_signal(|| false);
    let current = options.get(selected).cloned().unwrap_or_default();
    rsx! {
        div { class: "field",
            span { "{label}" }
            button { class: "input", onclick: move |_| open.set(true), "{current}" }
        }
        if open() {
            div { class: "overlay",
                div { class: "panel",
                    h3 { "{label}" }
                    for (i, o) in options.iter().enumerate() {
                        button { class: if i == selected { "option on" } else { "option" }, onclick: move |_| { open.set(false); onpick.call(i); }, "{o}" }
                    }
                    button { class: "option", onclick: move |_| open.set(false), "Cancel" }
                }
            }
        }
    }
}

#[component]
pub fn DateField(label: String, value: Date, onpick: EventHandler<Date>) -> Element {
    let st = use_context::<State>();
    let week_start = st.data.read().settings.week_start;
    let mut open = use_signal(|| false);
    let mut view = use_signal(|| value);
    let v = view();
    let first = Date { day: 1, ..v };
    let blanks = (first.weekday() + 7 - week_start) % 7;
    let names = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    let mut go = move |months: i64| {
        if let Some(d) = view().add_months(months) {
            view.set(d)
        }
    };
    rsx! {
        div { class: "field",
            span { "{label}" }
            button { class: "input", onclick: move |_| { view.set(value); open.set(true) }, "{value.short()} {value.year}" }
        }
        if open() {
            div { class: "overlay",
                div { class: "panel",
                    div { class: "row",
                        button { disabled: v.year <= MIN_YEAR, onclick: move |_| go(-12), "«" }
                        button { onclick: move |_| go(-1), "‹" }
                        strong { "{v.month_name()} {v.year}" }
                        button { onclick: move |_| go(1), "›" }
                        button { disabled: v.year >= MAX_YEAR, onclick: move |_| go(12), "»" }
                    }
                    div { class: "cal",
                        for i in 0..7u32 { b { {names[((week_start + i) % 7) as usize]} } }
                        for _ in 0..blanks { span {} }
                        for day in 1..=days_in_month(v.year, v.month) {
                            button { class: if (Date { day, ..v }) == value { "on" } else { "" },
                                onclick: move |_| { open.set(false); onpick.call(Date { day, ..view() }) }, "{day}" }
                        }
                    }
                    button { class: "option", onclick: move |_| open.set(false), "Cancel" }
                }
            }
        }
    }
}

#[component]
pub fn TimeField(
    label: String,
    hour: u32,
    minute: u32,
    onpick: EventHandler<(u32, u32)>,
) -> Element {
    let mut open = use_signal(|| false);
    let (h, m) = (hour, minute);
    let shown = format!("{hour:02}:{minute:02}");
    rsx! {
        div { class: "field",
            span { "{label}" }
            button { class: "input", onclick: move |_| open.set(true), "{shown}" }
        }
        if open() {
            div { class: "overlay",
                div { class: "panel",
                    h3 { "{shown}" }
                    b { "Hour" }
                    div { class: "cal six", for x in 0..24u32 { button { class: if x == h { "on" } else { "" }, onclick: move |_| onpick.call((x, m)), "{x:02}" } } }
                    b { "Minute" }
                    div { class: "cal six", for x in (0..60u32).step_by(5) { button { class: if x == m { "on" } else { "" }, onclick: move |_| onpick.call((h, x)), "{x:02}" } } }
                    div { class: "row",
                        button { onclick: move |_| onpick.call((h, (m + 59) % 60)), "− 1 min" }
                        button { onclick: move |_| onpick.call((h, (m + 1) % 60)), "+ 1 min" }
                    }
                    button { class: "option primary", onclick: move |_| open.set(false), "Done" }
                }
            }
        }
    }
}
