use crate::backup::vault;
use crate::platform;
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn Restore() -> Element {
    let mut st = use_context::<State>();
    let mut bytes = use_signal(|| None::<Vec<u8>>);
    let mut pass = use_signal(String::new);
    let mut found = use_signal(|| None::<(crate::domain::model::AppData, String)>);
    let choose = move |_: FormEvent| {
        found.set(None);
        spawn(async move {
            match platform::read_chosen_file(vault::MAX_FILE).await {
                Ok(b) => bytes.set(Some(b)),
                Err(e) => {
                    bytes.set(None);
                    st.say(e)
                }
            }
        });
    };
    let unlock = move |_: MouseEvent| {
        let Some(file) = bytes() else {
            st.say("Choose a backup file first.");
            return;
        };
        let secret = zeroize::Zeroizing::new(pass());
        st.busy.set(true);
        spawn(async move {
            let result = tokio::task::spawn_blocking(move || vault::open(&file, &secret)).await;
            st.busy.set(false);
            match result {
                Ok(Ok(o)) => {
                    let summary = format!(
                        "Backup from {} {} with {} tasks.",
                        o.created.date,
                        o.created.time_string(),
                        o.data.tasks.len()
                    );
                    found.set(Some((o.data, summary)))
                }
                Ok(Err(e)) => st.say(e.to_string()),
                Err(_) => st.say("The backup could not be opened."),
            }
        });
    };
    rsx! {
        div { class: "box",
            label { class: "field", span { "Backup zip file" } input { id: "restore-file", r#type: "file", accept: ".zip,application/zip", onchange: choose } }
            label { class: "field", span { "Passphrase" } input { class: "input", r#type: "password", value: "{pass}", oninput: move |e| pass.set(e.value()) } }
            button { class: "option", disabled: bytes.read().is_none(), onclick: unlock, "Open backup" }
            if let Some((data, summary)) = found() {
                p { "{summary} Restoring replaces everything on this phone." }
                button { class: "option primary",
                    onclick: move |_| if st.replace_all(data.clone()) { pass.set(String::new()); found.set(None); st.say("Backup restored.") },
                    "Replace everything"
                }
            }
        }
    }
}
