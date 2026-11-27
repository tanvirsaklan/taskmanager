//! Restoring from an encrypted backup: choose, unlock, review, replace.
//! Nothing on the device changes until every check has passed and the user
//! confirms.

use std::fs;
use std::sync::Arc;

use dioxus::prelude::*;
use taskcore::vault::{self, Backup, VaultError, MAX_FILE};
use taskcrypto::RustCrypto;
use zeroize::Zeroizing;

use crate::platform;
use crate::state::State;

/// Reads the private copy made by the file dialog, then removes it.
fn take_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let result = fs::metadata(path).map_err(|e| e.to_string()).and_then(|m| {
        if m.len() > MAX_FILE as u64 {
            Err(VaultError::TooLarge.to_string())
        } else {
            fs::read(path).map_err(|e| e.to_string())
        }
    });
    let _ = fs::remove_file(path);
    result
}

#[component]
pub fn Restore() -> Element {
    let state = use_context::<State>();
    let mut file = use_signal(|| None::<Arc<Vec<u8>>>);
    let mut passphrase = use_signal(String::new);
    let mut preview = use_signal(|| None::<Backup>);

    let choose = move |_: MouseEvent| {
        spawn(async move {
            match platform::import_file(MAX_FILE).await {
                Ok(Some(path)) => match take_file(&path) {
                    Ok(bytes) => {
                        preview.set(None);
                        file.set(Some(Arc::new(bytes)));
                    }
                    Err(message) => state.say(message),
                },
                Ok(None) => {}
                Err(message) => state.say(message),
            }
        });
    };

    let unlock = move |_: MouseEvent| {
        let Some(bytes) = file.peek().clone() else { return };
        let secret = Zeroizing::new(passphrase.peek().clone());
        let mut busy = state.busy;
        busy.set(Some("Checking and decrypting…"));
        spawn(async move {
            // Key derivation is slow on purpose; keep it off the UI thread.
            let result =
                tokio::task::spawn_blocking(move || vault::open(&RustCrypto, &secret, &bytes))
                    .await;
            busy.set(None);
            match result {
                Ok(Ok(backup)) => {
                    passphrase.set(String::new());
                    preview.set(Some(backup));
                }
                Ok(Err(error)) => state.say(error.to_string()),
                Err(_) => state.say("Decryption stopped unexpectedly."),
            }
        });
    };

    let apply = move |_: MouseEvent| {
        let Some(backup) = preview.peek().clone() else { return };
        let mut data = backup.data;
        data.onboarded = true;
        // Clear first: replacing the data may remove this screen.
        preview.set(None);
        file.set(None);
        if state.replace(data) {
            state.say("Everything has been restored.");
            state.ensure_permission();
        }
    };

    let summary = preview.read().as_ref().map(|b| {
        let owner = if b.data.settings.name.is_empty() {
            "no name".to_owned()
        } else {
            b.data.settings.name.clone()
        };
        format!(
            "Made on {} {} at {} · {} task(s) · {owner}",
            b.created.date.short(),
            b.created.date.year(),
            b.created.time_string(),
            b.data.tasks.len(),
        )
    });
    let existing = state.data.read().tasks.len();
    let chosen = file.read().is_some();

    rsx! {
        div { class: "card",
            strong { "Restore from backup" }
            if let Some(summary) = summary {
                p { "{summary}" }
                if existing > 0 {
                    p { class: "warning", "⚠ This replaces the {existing} task(s) on this device." }
                }
                div { class: "pair",
                    button { class: "button", onclick: move |_| preview.set(None), "Cancel" }
                    button { class: "button primary", onclick: apply, "Restore" }
                }
            } else {
                p { class: "muted", "Choose the .zip file you saved, then enter its passphrase." }
                button { class: "button", onclick: choose,
                    if chosen { "Choose a different file" } else { "Choose backup file" }
                }
                if chosen {
                    label { "Passphrase"
                        input {
                            r#type: "password",
                            autocomplete: "off",
                            value: "{passphrase}",
                            oninput: move |e| passphrase.set(e.value()),
                        }
                    }
                    button {
                        class: "button primary",
                        disabled: passphrase.read().is_empty(),
                        onclick: unlock,
                        "Unlock backup"
                    }
                }
            }
        }
    }
}
