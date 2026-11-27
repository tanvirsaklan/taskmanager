//! Screens and navigation.

mod charts;
mod components;
mod editor;
mod insights;
mod onboarding;
mod pickers;
mod restore;
mod settings;
mod tasks;
mod today;

use std::rc::Rc;
use std::time::Duration;

use dioxus::prelude::*;
use taskcore::ThemePref;

use crate::platform;
use crate::state::{self, Boot, State};

const STYLE: &str = include_str!("../../assets/style.css");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Today,
    Tasks,
    Insights,
    Settings,
}

const TABS: [(Tab, &str, &str); 4] = [
    (Tab::Today, "Today", "M4 11l8-7 8 7v9h-5v-6H9v6H4z"),
    (Tab::Tasks, "Tasks", "M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10"),
    (Tab::Insights, "Insights", "M4 20V10M10 20V4M16 20v-7M22 20H2"),
    (Tab::Settings, "Settings", "M4 7h10M18 7h2M16 5v4M4 17h2M10 17h10M8 15v4"),
];

#[component]
pub fn App() -> Element {
    // Storage is read once, before any screen exists.
    let boot = use_hook(|| Rc::new(state::boot()));
    rsx! {
        style { {STYLE} }
        match boot.as_ref() {
            Ok(boot) => rsx! { Shell { boot: boot.clone() } },
            Err(error) => rsx! {
                div { class: "app", "data-theme": "system",
                    div { class: "fatal",
                        h1 { "Task Manager could not start" }
                        p { "{error}" }
                        p { "Your saved data has not been changed. Close the app and try again." }
                    }
                }
            },
        }
    }
}

#[component]
fn Shell(boot: Boot) -> Element {
    let state = state::use_state_provider(&boot);
    let mut tab = use_signal(|| Tab::Today);

    use_effect(move || {
        state.resync();
    });
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            state.tick();
        }
    });
    let theme_pref = use_memo(move || state.data.read().settings.theme);
    use_effect(move || platform::set_theme(theme_pref()));

    let theme = match (theme_pref(), (state.system_dark)()) {
        (ThemePref::Light, _) | (ThemePref::System, Some(false)) => "light",
        (ThemePref::Dark, _) | (ThemePref::System, Some(true)) => "dark",
        (ThemePref::System, None) => "system",
    };
    let onboarded = state.data.read().onboarded;
    let current = tab();
    let editing = (state.editor)();
    let busy = (state.busy)();

    rsx! {
        div { class: "app", "data-theme": "{theme}",
            if !onboarded {
                main { onboarding::Onboarding {} }
            } else {
                // One template per tab, so every tab starts scrolled to the top.
                match current {
                    Tab::Today => rsx! { main { today::Today {} } },
                    Tab::Tasks => rsx! { main { tasks::Tasks {} } },
                    Tab::Insights => rsx! { main { insights::Insights {} } },
                    Tab::Settings => rsx! { main { settings::SettingsView {} } },
                }
                if matches!(current, Tab::Today | Tab::Tasks) {
                    button {
                        class: "fab",
                        aria_label: "New task",
                        onclick: move |_| {
                            let mut editor = state.editor;
                            editor.set(Some(None));
                        },
                        "+"
                    }
                }
                nav {
                    for (target, label, icon) in TABS {
                        button {
                            key: "{label}",
                            class: if current == target { "on" } else { "" },
                            onclick: move |_| tab.set(target),
                            svg { view_box: "0 0 24 24", path { d: "{icon}" } }
                            span { "{label}" }
                        }
                    }
                }
                if let Some(task_id) = editing {
                    editor::Editor { key: "{task_id:?}", task_id }
                }
            }
            components::Toast {}
            if let Some(message) = busy {
                div { class: "overlay",
                    div { class: "busy",
                        div { class: "spinner" }
                        p { "{message}" }
                    }
                }
            }
        }
    }
}
