use super::components::TaskTable;
use crate::domain::{model::Status, query};
use crate::state::State;
use dioxus::prelude::*;

#[component]
pub fn Tasks() -> Element {
    let st = use_context::<State>();
    let mut tab = use_signal(|| Status::Ongoing);
    let mut text = use_signal(String::new);
    let mut shown = use_signal(|| 40usize);
    let list = query::tasks_with(&st.data.read(), tab(), &text.read());
    let count = list.len();
    rsx! {
        h1 { "Tasks" }
        div { class: "seg",
            for (value, name) in [(Status::Done, "Completed"), (Status::Ongoing, "On-going"), (Status::NotDone, "Not done")] {
                button { class: if tab() == value { "on" } else { "" }, onclick: move |_| { tab.set(value); shown.set(40) }, "{name}" }
            }
        }
        input { class: "input", placeholder: "Search title, notes, category", value: "{text}",
            oninput: move |e| { text.set(e.value()); shown.set(40) } }
        p { class: "muted", "{count} tasks, newest deadline first" }
        if count == 0 {
            p { class: "muted box", "Nothing here." }
        } else {
            TaskTable { tasks: list.into_iter().take(shown()).collect::<Vec<_>>() }
        }
        if count > shown() { button { class: "option", onclick: move |_| shown += 40, "Show more" } }
    }
}
