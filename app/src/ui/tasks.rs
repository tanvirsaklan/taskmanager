//! Every task in one searchable, filterable list.

use dioxus::prelude::*;
use taskcore::query::{list, Filter, Sort};
use taskcore::{Priority, Repeat, Status};

use super::components::TaskCard;
use super::pickers::Choice;
use crate::state::State;

const PAGE: usize = 40;

const SORTS: [(Sort, &str); 4] = [
    (Sort::Deadline, "Sort: deadline"),
    (Sort::Priority, "Sort: priority"),
    (Sort::Title, "Sort: title"),
    (Sort::Newest, "Sort: newest"),
];

// Filter lists start with "Any ...", so entry `i` stands for `all[i - 1]`.
fn with_any<'a>(any: &'a str, names: impl Iterator<Item = &'a str>) -> Vec<String> {
    std::iter::once(any).chain(names).map(str::to_owned).collect()
}

fn position<T: Copy + PartialEq>(all: &[T], value: Option<T>) -> usize {
    value.and_then(|v| all.iter().position(|x| *x == v)).map_or(0, |i| i + 1)
}

fn pick<T: Copy>(all: &[T], index: usize) -> Option<T> {
    index.checked_sub(1).and_then(|i| all.get(i).copied())
}

#[component]
pub fn Tasks() -> Element {
    let state = use_context::<State>();
    let mut filter = use_signal(Filter::default);
    let mut sort = use_signal(|| Sort::Deadline);
    let mut shown = use_signal(|| PAGE);
    let now = (state.now)();

    let rows = list(&state.data.read(), &filter.read(), sort(), now);
    let categories = state.data.read().categories();
    let total = rows.len();
    let filtered = *filter.read() != Filter::default();
    let current = filter.read().clone();

    rsx! {
        header { h1 { "Tasks" } }
        input {
            class: "search",
            r#type: "search",
            placeholder: "Search title, notes or category",
            aria_label: "Search tasks",
            value: "{current.search}",
            oninput: move |e| filter.write().search = e.value(),
        }
        div { class: "filters",
            Choice {
                label: "Status",
                options: with_any("Any status", Status::ALL.iter().map(|s| s.label())),
                selected: position(Status::ALL, current.status),
                on_select: move |i: usize| filter.write().status = pick(Status::ALL, i),
            }
            Choice {
                label: "Repeat",
                options: with_any("Any repeat", Repeat::ALL.iter().map(|r| r.label())),
                selected: position(Repeat::ALL, current.repeat),
                on_select: move |i: usize| filter.write().repeat = pick(Repeat::ALL, i),
            }
            Choice {
                label: "Priority",
                options: with_any("Any priority", Priority::ALL.iter().map(|p| p.label())),
                selected: position(Priority::ALL, current.priority),
                on_select: move |i: usize| filter.write().priority = pick(Priority::ALL, i),
            }
            if !categories.is_empty() {
                Choice {
                    label: "Category",
                    options: with_any("Any category", categories.iter().map(String::as_str)),
                    selected: current
                        .category
                        .as_ref()
                        .and_then(|c| categories.iter().position(|x| x == c))
                        .map_or(0, |i| i + 1),
                    on_select: move |i: usize| {
                        let names = state.data.peek().categories();
                        filter.write().category = i.checked_sub(1).and_then(|n| names.get(n).cloned());
                    },
                }
            }
            Choice {
                label: "Sort by",
                options: SORTS.iter().map(|s| s.1.to_owned()).collect::<Vec<_>>(),
                selected: SORTS.iter().position(|s| s.0 == sort()).unwrap_or(0),
                on_select: move |i: usize| sort.set(SORTS[i].0),
            }
            label { class: "check",
                input {
                    r#type: "checkbox",
                    checked: current.overdue_only,
                    onchange: move |e| filter.write().overdue_only = e.checked(),
                }
                "Overdue only"
            }
        }
        div { class: "row",
            span { class: "muted", "{total} shown" }
            if filtered {
                button { class: "link", onclick: move |_| filter.set(Filter::default()), "Clear filters" }
            }
        }
        for row in rows.into_iter().take(shown()) {
            TaskCard {
                key: "{row.occurrence.task_id}-{row.occurrence.due.date}",
                occurrence: row.occurrence,
            }
        }
        if total > shown() {
            button { class: "button", onclick: move |_| shown += PAGE, "Show more" }
        }
        if total == 0 {
            div { class: "empty",
                p { if filtered { "No task matches these filters." } else { "No tasks yet. Tap + to add one." } }
            }
        }
    }
}
