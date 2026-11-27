//! First launch: choose a name, or bring everything back from a backup.

use dioxus::prelude::*;

use super::restore::Restore;
use crate::state::State;

#[component]
pub fn Onboarding() -> Element {
    let state = use_context::<State>();
    let mut name = use_signal(String::new);

    rsx! {
        header {
            h1 { "Welcome" }
            p { class: "muted", "Your tasks stay on this device. No account, no internet." }
        }
        div { class: "card",
            label { "Your name (optional)"
                input {
                    r#type: "text",
                    maxlength: "60",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                }
            }
            button {
                class: "button primary",
                onclick: move |_| {
                    let chosen = name.peek().clone();
                    let started = state.change(|data| {
                        data.set_name(&chosen)?;
                        data.onboarded = true;
                        Ok(())
                    });
                    if started.is_some() {
                        state.ensure_permission();
                    }
                },
                "Get started"
            }
        }
        h2 { "Used Task Manager before?" }
        Restore {}
    }
}
