//! Date, time and list pickers drawn inside the app. The popups Android opens
//! for date and time inputs and drop-down lists lock up the app, so none of
//! those elements are used.

use dioxus::prelude::*;
use taskcore::date::days_in_month;
use taskcore::{Date, DateTime};

use crate::state::State;

const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

#[component]
fn Popup(title: String, children: Element) -> Element {
    rsx! {
        div { class: "popup", role: "dialog",
            div { class: "panel",
                strong { "{title}" }
                {children}
            }
        }
    }
}

/// `value` and the reported change are "YYYY-MM-DD".
#[component]
pub fn DateField(label: String, value: String, on_change: EventHandler<String>) -> Element {
    let state = use_context::<State>();
    let today = state.now.read().date;
    let week_start = state.data.read().settings.week_start;
    let parsed = Date::parse(&value);
    let chosen = parsed.unwrap_or(today);
    let mut open = use_signal(|| false);
    // Any day of the month on screen.
    let mut month = use_signal(|| chosen);
    let shown = month();

    let first = Date::new(shown.year(), shown.month(), 1).unwrap_or(shown);
    let blanks = (first.weekday() + 7 - week_start % 7) % 7;
    let headings: Vec<&str> =
        (0..7u8).map(|i| WEEKDAYS[usize::from((week_start % 7 + i) % 7)]).collect();
    let days: Vec<(Date, &str)> = (0..days_in_month(shown.year(), shown.month()))
        .map(|i| {
            let day = first.add_days(i64::from(i));
            let class = if Some(day) == parsed {
                "on"
            } else if day == today {
                "today"
            } else {
                ""
            };
            (day, class)
        })
        .collect();
    let text =
        parsed.map_or_else(|| "Choose date".to_owned(), |d| format!("{} {}", d.short(), d.year()));
    let mut step = move |months: i64| {
        let next = month.peek().add_months(months);
        if let Some(next) = next {
            month.set(next);
        }
    };

    rsx! {
        div { class: "field",
            span { "{label}" }
            button {
                class: "picker-button",
                onclick: move |_| {
                    month.set(chosen);
                    open.set(true);
                },
                "{text}"
            }
            if open() {
                Popup { title: label.clone(),
                    div { class: "row",
                        button { class: "button", aria_label: "Previous year", onclick: move |_| step(-12), "«" }
                        button { class: "button", aria_label: "Previous month", onclick: move |_| step(-1), "‹" }
                        strong { "{shown.month_name()} {shown.year()}" }
                        button { class: "button", aria_label: "Next month", onclick: move |_| step(1), "›" }
                        button { class: "button", aria_label: "Next year", onclick: move |_| step(12), "»" }
                    }
                    div { class: "picks",
                        for heading in headings {
                            span { key: "{heading}", class: "heading", "{heading}" }
                        }
                        for n in 0..blanks {
                            span { key: "blank{n}" }
                        }
                        for (day, class) in days {
                            button {
                                key: "{day}",
                                class: "{class}",
                                onclick: move |_| {
                                    open.set(false);
                                    on_change.call(day.to_string());
                                },
                                "{day.day()}"
                            }
                        }
                    }
                    button { class: "button", onclick: move |_| open.set(false), "Cancel" }
                }
            }
        }
    }
}

/// `value` and the reported change are 24-hour "HH:MM".
#[component]
pub fn TimeField(label: String, value: String, on_change: EventHandler<String>) -> Element {
    let current = DateTime::parse("2000-01-01", &value).map_or((9, 0), |t| (t.hour(), t.minute()));
    let mut open = use_signal(|| false);
    let mut picked = use_signal(|| current);
    let (hour, minute) = picked();
    let mut nudge = move |by: u8| {
        let next = (picked.peek().1 + by) % 60;
        picked.write().1 = next;
    };

    rsx! {
        div { class: "field",
            span { "{label}" }
            button {
                class: "picker-button",
                onclick: move |_| {
                    picked.set(current);
                    open.set(true);
                },
                "{value}"
            }
            if open() {
                Popup { title: label.clone(),
                    div { class: "clock", "{hour:02}:{minute:02}" }
                    span { class: "muted", "Hour" }
                    div { class: "picks six",
                        for h in 0..24u8 {
                            button {
                                key: "{h}",
                                class: if h == hour { "on" } else { "" },
                                onclick: move |_| picked.write().0 = h,
                                "{h:02}"
                            }
                        }
                    }
                    span { class: "muted", "Minute" }
                    div { class: "picks six",
                        for step in 0..12u8 {
                            button {
                                key: "{step}",
                                class: if step * 5 == minute { "on" } else { "" },
                                onclick: move |_| picked.write().1 = step * 5,
                                "{step * 5:02}"
                            }
                        }
                    }
                    div { class: "pair",
                        button { class: "button", onclick: move |_| nudge(59), "− 1 min" }
                        button { class: "button", onclick: move |_| nudge(1), "+ 1 min" }
                    }
                    div { class: "pair",
                        button { class: "button", onclick: move |_| open.set(false), "Cancel" }
                        button {
                            class: "button primary",
                            onclick: move |_| {
                                let (hour, minute) = *picked.peek();
                                open.set(false);
                                on_change.call(format!("{hour:02}:{minute:02}"));
                            },
                            "Set time"
                        }
                    }
                }
            }
        }
    }
}

/// Picks one entry from a list.
#[component]
pub fn Choice(
    label: String,
    options: Vec<String>,
    selected: usize,
    on_select: EventHandler<usize>,
) -> Element {
    let mut open = use_signal(|| false);
    let current = options.get(selected).cloned().unwrap_or_default();

    rsx! {
        button {
            class: "picker-button choice",
            aria_label: "{label}: {current}",
            onclick: move |_| open.set(true),
            span { "{current}" }
            span { "▾" }
        }
        if open() {
            Popup { title: label.clone(),
                div { class: "options",
                    for (index, name) in options.into_iter().enumerate() {
                        button {
                            key: "{index}",
                            class: if index == selected { "on" } else { "" },
                            onclick: move |_| {
                                open.set(false);
                                on_select.call(index);
                            },
                            "{name}"
                        }
                    }
                }
                button { class: "button", onclick: move |_| open.set(false), "Cancel" }
            }
        }
    }
}
