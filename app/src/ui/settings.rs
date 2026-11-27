use std::fs;
use std::io::Write;

use dioxus::prelude::*;
use taskcore::vault::{self, MIN_PASSPHRASE};
use taskcore::ThemePref;
use taskcrypto::RustCrypto;
use zeroize::Zeroizing;

use super::components::Segmented;
use super::restore::Restore;
use crate::platform;
use crate::state::State;

#[component]
pub fn SettingsView() -> Element {
    let state = use_context::<State>();
    let mut name = use_signal(String::new);
    // Follow the saved name, including after a restore.
    let saved_name = use_memo(move || state.data.read().settings.name.clone());
    use_effect(move || name.set(saved_name()));
    let settings = state.data.read().settings.clone();
    let status = state.notify.read().clone();
    let granted = status.permission == "granted";

    rsx! {
        header { h1 { "Settings" } }

        section {
            h2 { "Profile" }
            div { class: "card",
                label { "Your name"
                    input {
                        r#type: "text",
                        maxlength: "60",
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                }
                button {
                    class: "button primary",
                    disabled: name.read().trim() == settings.name,
                    onclick: move |_| {
                        let chosen = name.peek().clone();
                        if state.change(|data| data.set_name(&chosen)).is_some() {
                            state.say("Name saved.");
                        }
                    },
                    "Save name"
                }
            }
        }

        section {
            h2 { "Appearance" }
            div { class: "card",
                Segmented {
                    options: ThemePref::ALL.iter().map(|t| t.label().to_owned()).collect::<Vec<_>>(),
                    selected: usize::from(settings.theme.tag()),
                    on_select: move |i: usize| {
                        state.change(|data| {
                            data.settings.theme = ThemePref::ALL[i];
                            Ok(())
                        });
                    },
                }
                p { class: "muted", "System follows your phone's light or dark mode." }
                div { class: "field", span { "Week starts on" }
                    Segmented {
                        options: vec!["Saturday".to_owned(), "Sunday".to_owned(), "Monday".to_owned()],
                        selected: match settings.week_start { 5 => 0, 6 => 1, _ => 2 },
                        on_select: move |i: usize| {
                            state.change(|data| {
                                data.settings.week_start = [5, 6, 0][i];
                                Ok(())
                            });
                        },
                    }
                }
            }
        }

        section {
            h2 { "Notifications" }
            div { class: "card",
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: settings.notifications,
                        onchange: move |e| {
                            let on = e.checked();
                            state.change(|data| {
                                data.settings.notifications = on;
                                Ok(())
                            });
                            if on {
                                state.ensure_permission();
                            }
                        },
                    }
                    "Send reminders on this device"
                }
                if settings.notifications {
                    label { class: "check",
                        input {
                            r#type: "checkbox",
                            checked: settings.deadline_alerts,
                            onchange: move |e| {
                                let on = e.checked();
                                state.change(|data| {
                                    data.settings.deadline_alerts = on;
                                    Ok(())
                                });
                            },
                        }
                        "Also alert when a deadline is reached"
                    }
                    if status.permission == "unsupported" {
                        p { class: "muted", "Notifications are not available in the desktop preview." }
                    } else if !granted {
                        p { class: "warning", "⚠ Notification permission is not granted." }
                        button {
                            class: "button primary",
                            onclick: move |_| state.ensure_permission(),
                            "Allow notifications"
                        }
                    } else {
                        if platform::IS_ANDROID && !status.exact {
                            p { class: "warning", "⚠ Android may deliver alerts late until exact alarms are allowed." }
                            button {
                                class: "button",
                                onclick: move |_| {
                                    if let Err(error) = platform::open_exact_alarm_settings() {
                                        state.say(error);
                                    }
                                },
                                "Allow exact alarms"
                            }
                        }
                        button {
                            class: "button",
                            onclick: move |_| {
                                if let Err(error) = platform::test_notification() {
                                    state.say(error);
                                }
                            },
                            "Send a test notification"
                        }
                    }
                    p { class: "muted",
                        "Phones limit how many alerts can wait at once. Open the app now and then to keep them scheduled."
                    }
                }
            }
        }

        section {
            h2 { "Backup" }
            CreateBackup {}
            Restore {}
        }
    }
}

#[component]
fn CreateBackup() -> Element {
    let state = use_context::<State>();
    let mut first = use_signal(String::new);
    let mut second = use_signal(String::new);
    let mut visible = use_signal(|| false);
    let field = if visible() { "text" } else { "password" };
    let mismatch = !second.read().is_empty() && *first.read() != *second.read();

    let create = move |_: MouseEvent| {
        if *first.peek() != *second.peek() {
            return state.say("The passphrases do not match.");
        }
        if let Err(error) = vault::check_passphrase(&first.peek()) {
            return state.say(error.to_string());
        }
        let secret = Zeroizing::new(first.peek().clone());
        let data = state.data.peek().clone();
        let now = *state.now.peek();
        let outbox = state.dir.peek().join("outbox");
        let name = format!("tasks-backup-{}-{:02}{:02}.zip", now.date, now.hour(), now.minute());
        let mut busy = state.busy;
        busy.set(Some("Encrypting and verifying…"));
        spawn(async move {
            let path = outbox.join(&name);
            let target = path.clone();
            let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
                let bytes =
                    vault::create(&RustCrypto, &secret, &data, now).map_err(|e| e.to_string())?;
                fs::create_dir_all(&outbox).map_err(|e| e.to_string())?;
                let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
                out.write_all(&bytes).and_then(|()| out.sync_all()).map_err(|e| e.to_string())
            })
            .await;
            busy.set(None);
            match written {
                Ok(Ok(())) => match platform::export_file(path.clone(), &name).await {
                    Ok(true) => {
                        first.set(String::new());
                        second.set(String::new());
                        state.say("Backup saved. Keep the passphrase safe.");
                    }
                    Ok(false) => state.say("Backup cancelled."),
                    Err(message) => state.say(message),
                },
                Ok(Err(message)) => state.say(message),
                Err(_) => state.say("Encryption stopped unexpectedly."),
            }
            let _ = fs::remove_file(path);
        });
    };

    rsx! {
        div { class: "card",
            strong { "Create encrypted backup" }
            p { class: "muted",
                "Saves a .zip with all tasks, history and settings. Only your passphrase can open it, and it cannot be recovered if forgotten."
            }
            label { "Passphrase (at least {MIN_PASSPHRASE} characters)"
                input {
                    r#type: "{field}",
                    autocomplete: "off",
                    autocapitalize: "off",
                    spellcheck: "false",
                    value: "{first}",
                    oninput: move |e| first.set(e.value()),
                }
            }
            label { "Repeat passphrase"
                input {
                    r#type: "{field}",
                    autocomplete: "off",
                    autocapitalize: "off",
                    spellcheck: "false",
                    value: "{second}",
                    oninput: move |e| second.set(e.value()),
                }
            }
            if mismatch {
                p { class: "warning", "⚠ The passphrases do not match yet." }
            }
            label { class: "check",
                input {
                    r#type: "checkbox",
                    checked: visible(),
                    onchange: move |e| visible.set(e.checked()),
                }
                "Show passphrase"
            }
            button {
                class: "button primary",
                disabled: first.read().is_empty() || second.read().is_empty(),
                onclick: create,
                "Create and save backup"
            }
        }
    }
}
