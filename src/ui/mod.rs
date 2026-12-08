mod charts;
mod components;
mod editor;
mod finance;
mod finance_editor;
mod home;
mod icons;
mod insights;
mod money_insights;
mod onboarding;
mod pickers;
mod restore;
mod routine_editor;
mod routines;
mod settings;
mod tasks;

use crate::domain::model::{Entry, Routine, Task, ThemePref};
use crate::state::{use_state_provider, Boot, Edit, State};
use dioxus::prelude::*;
use icons::{Glyph, Icon};

const CSS: &str = include_str!("../../assets/style.css");

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Tasks,
    Routines,
    Finance,
    Insights,
    Settings,
}

#[component]
pub fn App() -> Element {
    let mut st: State = use_state_provider();
    let mut tab = use_signal(|| Tab::Home);
    let mut chooser = use_signal(|| false);
    let theme = match st.data.read().settings.theme {
        ThemePref::System => "system",
        ThemePref::Light => "light",
        ThemePref::Dark => "dark",
    };
    let onboarded = st.data.read().settings.onboarded;
    let boot = (st.boot)();
    rsx! {
        style { {CSS} }
        div { class: "app", "data-theme": theme,
            match boot {
                Boot::Loading => rsx! { main { p { "Loading…" } } },
                Boot::Failed => rsx! { main { h1 { "Cannot start" } p { "The app folder or the phone's clock could not be read." } } },
                Boot::Damaged => rsx! { main { h1 { "Your data file is damaged" } p { "The damaged files were kept. You can restore from a backup." } restore::Restore {} } },
                Boot::Ready => rsx! {
                    if !onboarded {
                        onboarding::Onboarding {}
                    } else {
                        main {
                            match tab() {
                                Tab::Home => rsx! { home::Home {} },
                                Tab::Tasks => rsx! { tasks::Tasks {} },
                                Tab::Routines => rsx! { routines::Routines {} },
                                Tab::Finance => rsx! { finance::Finance {} },
                                Tab::Insights => rsx! { insights::Insights {} },
                                Tab::Settings => rsx! { settings::SettingsScreen {} },
                            }
                        }
                        button { class: "fab", "aria-label": "Add", title: "Add", onclick: move |_| chooser.set(true), Icon { glyph: Glyph::Add } }
                        nav {
                            for (t, label, glyph) in [(Tab::Home, "Home", Glyph::Home), (Tab::Tasks, "Tasks", Glyph::TaskAlt), (Tab::Routines, "Routines", Glyph::Repeat), (Tab::Finance, "Finance", Glyph::Wallet), (Tab::Insights, "Insights", Glyph::BarChart), (Tab::Settings, "Settings", Glyph::Settings)] {
                                button { class: if tab() == t { "on" } else { "" }, "aria-label": label, title: label,
                                    "aria-current": if tab() == t { "page" } else { "false" },
                                    onclick: move |_| tab.set(t), Icon { glyph } }
                            }
                        }
                        match (st.editor)() {
                            Some(Edit::Task(t)) => rsx! { editor::Editor { key: "t{t.id}", initial: t.clone() } },
                            Some(Edit::Routine(r)) => rsx! { routine_editor::RoutineEditor { key: "r{r.id}", initial: r.clone() } },
                            Some(Edit::Income(e)) => rsx! { finance_editor::EntryEditor { key: "i{e.id}", initial: e.clone(), expense: false } },
                            Some(Edit::Expense(e)) => rsx! { finance_editor::EntryEditor { key: "x{e.id}", initial: e.clone(), expense: true } },
                            Some(Edit::IncomeCat(c)) => rsx! { finance_editor::CategoryEditor { key: "ic{c.id}", initial: c.clone(), expense: false } },
                            Some(Edit::ExpenseCat(c)) => rsx! { finance_editor::CategoryEditor { key: "xc{c.id}", initial: c.clone(), expense: true } },
                            None => rsx! {},
                        }
                        if chooser() {
                            div { class: "overlay",
                                div { class: "panel",
                                    h3 { "Add" }
                                    button { class: "option primary",
                                        onclick: move |_| {
                                            chooser.set(false);
                                            let now = (st.now)();
                                            let due = now.add_minutes(24 * 60).unwrap_or(now);
                                            st.editor.set(Some(Edit::Task(Task::blank(due, now))));
                                        },
                                        "New task"
                                    }
                                    button { class: "option primary",
                                        onclick: move |_| { chooser.set(false); st.editor.set(Some(Edit::Routine(Routine::blank((st.now)())))); },
                                        "New routine"
                                    }
                                    button { class: "option primary", onclick: move |_| { chooser.set(false); open_entry(st, true) }, "New expense" }
                                    button { class: "option primary", onclick: move |_| { chooser.set(false); open_entry(st, false) }, "New income" }
                                    button { class: "option", onclick: move |_| chooser.set(false), "Cancel" }
                                }
                            }
                        }
                    }
                },
            }
            if let Some(msg) = (st.toast)() {
                button { class: "toast", onclick: move |_| st.toast.set(None), "{msg}  ✕" }
            }
            if (st.busy)() {
                div { class: "overlay", div { class: "panel", "Working… this can take a few seconds." } }
            }
        }
    }
}

/// Opens a blank income or expense, or explains that a category is needed first.
fn open_entry(mut st: State, expense: bool) {
    let first = st.data.peek().cats(expense).first().map(|c| c.id);
    match first {
        Some(id) => {
            let e = Entry::blank((st.now)().date, id);
            st.editor.set(Some(if expense {
                Edit::Expense(e)
            } else {
                Edit::Income(e)
            }));
        }
        None => st.say("Add a category first: Finance > Categories."),
    }
}
