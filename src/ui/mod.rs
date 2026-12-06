mod charts;
mod components;
mod editor;
mod home;
mod insights;
mod onboarding;
mod pickers;
mod restore;
mod routine_editor;
mod routines;
mod settings;
mod tasks;

use crate::domain::model::{Routine, Task, ThemePref};
use crate::state::{use_state_provider, Boot, Edit, State};
use dioxus::prelude::*;

const CSS: &str = include_str!("../../assets/style.css");

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Tasks,
    Routines,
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
                                Tab::Insights => rsx! { insights::Insights {} },
                                Tab::Settings => rsx! { settings::SettingsScreen {} },
                            }
                        }
                        button { class: "fab", "aria-label": "Add", onclick: move |_| chooser.set(true), "+" }
                        nav {
                            for (t, label) in [(Tab::Home, "Home"), (Tab::Tasks, "Tasks"), (Tab::Routines, "Routines"), (Tab::Insights, "Insights"), (Tab::Settings, "Settings")] {
                                button { class: if tab() == t { "on" } else { "" }, onclick: move |_| tab.set(t), "{label}" }
                            }
                        }
                        match (st.editor)() {
                            Some(Edit::Task(t)) => rsx! { editor::Editor { key: "t{t.id}", initial: t.clone() } },
                            Some(Edit::Routine(r)) => rsx! { routine_editor::RoutineEditor { key: "r{r.id}", initial: r.clone() } },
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
