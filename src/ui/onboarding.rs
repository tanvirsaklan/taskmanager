use super::restore::Restore;
use crate::domain::model::MAX_NAME;
use crate::platform;
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn Onboarding() -> Element {
    let st = use_context::<State>();
    let mut name = use_signal(String::new);
    let mut restoring = use_signal(|| false);
    rsx! {
        main {
            h1 { "Welcome" }
            p { "Your tasks stay on this phone. New here? Type your name and tap Start." }
            label { class: "field", span { "Your name" } input { class: "input", maxlength: "{MAX_NAME}", value: "{name}", oninput: move |e| name.set(e.value()) } }
            button { class: "option primary", disabled: name.read().trim().is_empty(),
                onclick: move |_| {
                    let n: String = name().trim().chars().take(MAX_NAME).collect();
                    if st.apply(|d| { d.settings.name = n; d.settings.onboarded = true; Ok(()) }) { let _ = platform::request_notifications(); }
                },
                "Start"
            }
            button { class: "option", onclick: move |_| restoring.toggle(),
                if restoring() { "Hide restore" } else { "I have a backup from before" }
            }
            if restoring() {
                p { class: "muted", "Only for bringing back old tasks after reinstalling. Choose the zip you saved and enter its passphrase." }
                Restore {}
            }
        }
    }
}
