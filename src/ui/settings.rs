use super::pickers::Choice;
use super::restore::Restore;
use crate::backup::vault::{self, Cost};
use crate::domain::model::{ThemePref, MAX_NAME};
use crate::platform::{self, NotifyStatus};
use crate::state::State;
use dioxus::prelude::*;

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[component]
pub fn SettingsScreen() -> Element {
    let mut st = use_context::<State>();
    let s = st.data.read().settings.clone();
    let mut name = use_signal(|| s.name.clone());
    let mut first = use_signal(String::new);
    let mut second = use_signal(String::new);
    let status = match (st.notify)() {
        NotifyStatus::Granted => "Allowed",
        NotifyStatus::Denied => "Not allowed",
        NotifyStatus::Unsupported => "Not available here",
    };
    let backup = move |_: MouseEvent| {
        if first() != second() {
            st.say("The two passphrases are different.");
            return;
        }
        if let Err(e) = vault::check_passphrase(&first.peek()) {
            st.say(e.to_string());
            return;
        }
        let secret = zeroize::Zeroizing::new(first());
        let data = st.data.peek().clone();
        let now = (st.now)();
        st.busy.set(true);
        spawn(async move {
            let file = format!(
                "tasks-backup-{}-{:02}{:02}.zip",
                now.date, now.hour, now.minute
            );
            let result = tokio::task::spawn_blocking(move || {
                let bytes =
                    vault::create(&data, &secret, now, Cost::DEFAULT).map_err(|e| e.to_string())?;
                platform::save_file(&bytes, &file)
            })
            .await;
            st.busy.set(false);
            match result {
                Ok(Ok(msg)) => {
                    first.set(String::new());
                    second.set(String::new());
                    st.say(msg)
                }
                Ok(Err(e)) => st.say(e),
                Err(_) => st.say("The backup failed."),
            }
        });
    };
    rsx! {
        h1 { "Settings" }
        label { class: "field", span { "Your name" } input { class: "input", maxlength: "{MAX_NAME}", value: "{name}", oninput: move |e| name.set(e.value()) } }
        button { class: "option", onclick: move |_| { let n: String = name().trim().chars().take(MAX_NAME).collect(); if st.apply(|d| { d.settings.name = n; Ok(()) }) { st.say("Name saved.") } }, "Save name" }
        Choice { label: "Theme", options: ThemePref::ALL.iter().map(|t| t.label().to_string()).collect::<Vec<_>>(), selected: s.theme.tag() as usize,
            onpick: move |i: usize| { st.apply(|d| { d.settings.theme = ThemePref::ALL[i]; Ok(()) }); } }
        Choice { label: "Week starts on", options: DAYS.map(String::from).to_vec(), selected: s.week_start as usize,
            onpick: move |i: usize| { st.apply(|d| { d.settings.week_start = i as u32; Ok(()) }); } }
        h2 { "Notifications" }
        p { "Permission: {status}" }
        label { class: "check", input { r#type: "checkbox", checked: s.notify, onchange: move |e| { let on = e.checked(); st.apply(|d| { d.settings.notify = on; Ok(()) }); } } "Show alerts" }
        button { class: "option", onclick: move |_| if let Err(e) = platform::request_notifications() { st.say(e) }, "Ask for permission" }
        button { class: "option", onclick: move |_| if let Err(e) = platform::show_notification(1, "Test alert", "Notifications work.") { st.say(e) }, "Send a test alert" }
        p { class: "muted", "Alerts are shown while the app is running. They cannot arrive while it is closed or paused by Android; you see them when you open it again." }
        h2 { "Backup" }
        p { class: "muted", "A forgotten passphrase cannot be recovered. Use at least 10 characters." }
        label { class: "field", span { "Passphrase" } input { class: "input", r#type: "password", value: "{first}", oninput: move |e| first.set(e.value()) } }
        label { class: "field", span { "Repeat passphrase" } input { class: "input", r#type: "password", value: "{second}", oninput: move |e| second.set(e.value()) } }
        button { class: "option primary", onclick: backup, "Create and save backup" }
        h2 { "Restore" }
        Restore {}
    }
}
