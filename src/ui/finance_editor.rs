use super::pickers::{Choice, DateField};
use crate::domain::{date::Date, finance, model::*};
use crate::state::State;
use dioxus::prelude::*;

/// Editor for one income or one expense. Amounts are typed as text and kept to two decimals.
#[component]
pub fn EntryEditor(initial: Entry, expense: bool) -> Element {
    let mut st = use_context::<State>();
    let mut e = use_signal(|| initial.clone());
    let mut amount = use_signal(|| {
        if initial.amount > 0 {
            finance::plain_money(initial.amount)
        } else {
            String::new()
        }
    });
    let mut confirm = use_signal(|| false);
    let cats = st.data.read().cats(expense).clone();
    let names: Vec<String> = cats.iter().map(|c| c.name.clone()).collect();
    let entry = e();
    let id = entry.id;
    let selected = cats
        .iter()
        .position(|c| c.id == entry.category)
        .unwrap_or(usize::MAX);
    let parsed = finance::parse_money(&amount.read());
    let shown_amount = parsed.map(finance::format_money);
    let (what, title_label) = if expense {
        ("expense", "Name")
    } else {
        ("income", "Source name")
    };
    let save = {
        let cats = cats.clone();
        move |_: MouseEvent| {
            let Some(cents) = finance::parse_money(&amount.peek()) else {
                st.say("Enter the amount as a number, like 12.50.");
                return;
            };
            let mut x = e();
            x.amount = cents;
            x.title = x.title.trim().to_string();
            if !cats.iter().any(|c| c.id == x.category) {
                st.say("Choose a category.");
                return;
            }
            if st.apply(|d| {
                if x.id == 0 {
                    d.add_entry(expense, x).map(|_| ())
                } else {
                    d.edit_entry(expense, x)
                }
            }) {
                st.editor.set(None);
            }
        }
    };
    rsx! {
        div { class: "sheet",
            div { class: "row",
                h2 { if id == 0 { "New {what}" } else { "Edit {what}" } }
                button { onclick: move |_| st.editor.set(None), "Close" }
            }
            label { class: "field", span { "{title_label}" }
                input { class: "input", value: "{entry.title}", maxlength: "{MAX_TITLE}", oninput: move |ev| e.write().title = ev.value() }
            }
            label { class: "field", span { "Amount" }
                input { class: "input", r#type: "text", inputmode: "decimal", placeholder: "0.00", value: "{amount}", oninput: move |ev| amount.set(ev.value()) }
            }
            if let Some(a) = shown_amount { p { class: "muted", "Will be saved as {a} (two decimals)." } }
            else if !amount.read().trim().is_empty() { p { class: "warn", "This is not a valid amount." } }
            if cats.is_empty() {
                p { class: "warn", "No categories yet. Close this and add one in Finance > Categories." }
            } else {
                Choice { label: "Category", options: names, selected: selected,
                    onpick: { let cats = cats.clone(); move |i: usize| if let Some(c) = cats.get(i) { e.write().category = c.id } } }
            }
            DateField { label: "Date", value: entry.date, onpick: move |d: Date| e.write().date = d }
            label { class: "field", span { "Additional note" }
                textarea { class: "input", rows: "3", value: "{entry.note}", maxlength: "{MAX_NOTES}", oninput: move |ev| e.write().note = ev.value() }
            }
            button { class: "option primary", onclick: save, "Save" }
            if id != 0 {
                button { class: "option danger",
                    onclick: move |_| if confirm() { if st.apply(|d| { d.delete_entry(expense, id); Ok(()) }) { st.editor.set(None); } } else { confirm.set(true) },
                    if confirm() { "Tap again to delete for good" } else { "Delete {what}" }
                }
            }
        }
    }
}

/// Editor for a category. Expense categories also have a monthly limit (0 or empty: none).
#[component]
pub fn CategoryEditor(initial: Category, expense: bool) -> Element {
    let mut st = use_context::<State>();
    let mut c = use_signal(|| initial.clone());
    let mut limit = use_signal(|| {
        if initial.limit > 0 {
            finance::plain_money(initial.limit)
        } else {
            String::new()
        }
    });
    let mut confirm = use_signal(|| false);
    let cat = c();
    let id = cat.id;
    let kind = if expense { "expense" } else { "income" };
    let save = move |_: MouseEvent| {
        let mut x = c();
        x.name = x.name.trim().to_string();
        x.limit = if !expense || limit.peek().trim().is_empty() {
            0
        } else {
            match finance::parse_money(&limit.peek()) {
                Some(v) => v,
                None => {
                    st.say("Enter the limit as a number, like 250.00.");
                    return;
                }
            }
        };
        if st.apply(|d| {
            if x.id == 0 {
                d.add_category(expense, x).map(|_| ())
            } else {
                d.edit_category(expense, x)
            }
        }) {
            st.editor.set(None);
        }
    };
    rsx! {
        div { class: "sheet",
            div { class: "row",
                h2 { if id == 0 { "New {kind} category" } else { "Edit {kind} category" } }
                button { onclick: move |_| st.editor.set(None), "Close" }
            }
            label { class: "field", span { "Name" }
                input { class: "input", value: "{cat.name}", maxlength: "{MAX_CATEGORY}", oninput: move |ev| c.write().name = ev.value() }
            }
            if expense {
                label { class: "field", span { "Max amount per month (optional)" }
                    input { class: "input", r#type: "text", inputmode: "decimal", placeholder: "0.00", value: "{limit}", oninput: move |ev| limit.set(ev.value()) }
                }
                p { class: "muted", "You get a yellow alert at 80% and a red one when the limit is reached. You can always add more expenses." }
            }
            button { class: "option primary", onclick: save, "Save" }
            if id != 0 {
                button { class: "option danger",
                    onclick: move |_| if confirm() { if st.apply(|d| d.delete_category(expense, id)) { st.editor.set(None); } } else { confirm.set(true) },
                    if confirm() { "Tap again to delete" } else { "Delete category" }
                }
                p { class: "muted", "A category that still has entries cannot be deleted." }
            }
        }
    }
}
