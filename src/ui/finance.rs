use crate::domain::{
    date::Date,
    finance::{self, Level},
    model::*,
};
use crate::platform;
use crate::report::finance::{self as report, ReportKind};
use crate::state::{Edit, State};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Sub {
    Expense,
    Income,
    Categories,
}

/// Runs the PDF builder off the UI thread, then saves the file.
fn export(mut st: State, kind: ReportKind) {
    let data = st.data.peek().clone();
    let today = (st.now)().date;
    st.busy.set(true);
    spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            let (name, bytes) = report::build(&data, kind, today)?;
            platform::save_file(&bytes, &name)
        })
        .await;
        st.busy.set(false);
        match result {
            Ok(Ok(msg)) => st.say(msg),
            Ok(Err(e)) => st.say(e),
            Err(_) => st.say("The report failed."),
        }
    });
}

fn lvl_class(l: Level) -> &'static str {
    match l {
        Level::Ok => "",
        Level::Yellow => "lvl1",
        Level::Red => "lvl2",
    }
}

fn lvl_text(l: Level) -> &'static str {
    match l {
        Level::Ok => "",
        Level::Yellow => "Near limit",
        Level::Red => "Limit reached",
    }
}

#[component]
pub fn Finance() -> Element {
    let mut st = use_context::<State>();
    let mut sub = use_signal(|| Sub::Expense);
    let mut month = use_signal(|| (st.now)().date);
    let mut shown = use_signal(|| 40usize);
    let data = st.data.read().clone();
    let m = month();
    let (from, to) = finance::month_bounds(m.year, m.month);
    let income = finance::total(&data.incomes, from, to);
    let spent = finance::total(&data.expenses, from, to);
    let saved = income - spent;
    let rows = finance::budget_rows(&data, m.year, m.month);
    let s = sub();
    let expense = s == Sub::Expense;
    let mut list: Vec<Entry> = data
        .entries(expense)
        .iter()
        .filter(|e| e.date >= from && e.date <= to)
        .cloned()
        .collect();
    list.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
    let count = list.len();
    let today = (st.now)().date;
    let default_date = if today >= from && today <= to {
        today
    } else {
        from
    };
    let mut add_entry = move |expense: bool| {
        let cats = st.data.peek().cats(expense).clone();
        let Some(first) = cats.first() else {
            st.say("Add a category first (Categories tab).");
            return;
        };
        let e = Entry::blank(default_date, first.id);
        st.editor.set(Some(if expense {
            Edit::Expense(e)
        } else {
            Edit::Income(e)
        }));
    };
    let mut new_cat = move |expense: bool| {
        let c = Category {
            id: 0,
            name: String::new(),
            limit: 0,
        };
        st.editor.set(Some(if expense {
            Edit::ExpenseCat(c)
        } else {
            Edit::IncomeCat(c)
        }));
    };
    rsx! {
        h1 { "Finance" }
        div { class: "seg",
            for (value, name) in [(Sub::Expense, "Expenses"), (Sub::Income, "Income"), (Sub::Categories, "Categories")] {
                button { class: if s == value { "on" } else { "" }, onclick: move |_| { sub.set(value); shown.set(40) }, "{name}" }
            }
        }
        div { class: "row",
            button { "aria-label": "Previous month", onclick: move |_| { if let Some(d) = month().add_months(-1) { month.set(d) } }, "‹" }
            strong { "{m.month_name()} {m.year}" }
            button { "aria-label": "Next month", onclick: move |_| { if let Some(d) = month().add_months(1) { month.set(d) } }, "›" }
        }
        div { class: "tiles three",
            div { b { class: "inc", "{finance::format_money(income)}" } "income" }
            div { b { class: "exp", "{finance::format_money(spent)}" } "expenses" }
            div { b { "{finance::format_money(saved)}" } "savings" }
        }
        if s != Sub::Categories {
            button { class: "option primary", onclick: move |_| add_entry(expense), if expense { "Add expense" } else { "Add income" } }
        }
        if expense || s == Sub::Categories {
            h2 { "Monthly limits" }
            if rows.iter().all(|r| r.limit == 0) { p { class: "muted", "No limits set. Add a limit to an expense category to get alerts." } }
            for r in rows.iter().filter(|r| r.limit > 0) {
                div { key: "{r.id}", class: format!("box {}", lvl_class(r.level)),
                    div { class: "row", strong { "{r.name}" } span { "{finance::format_money(r.spent)} / {finance::format_money(r.limit)}" } }
                    div { class: "bar", div { style: "width: {r.percent.unwrap_or(0).min(100)}%" } }
                    small { "{r.percent.unwrap_or(0)}% used" if r.level != Level::Ok { " · {lvl_text(r.level)}" } }
                }
            }
        }
        if s == Sub::Categories {
            h2 { "Expense categories" }
            for c in data.expense_cats.iter().cloned() {
                button { key: "e{c.id}", class: "option left", onclick: { let c = c.clone(); move |_| st.editor.set(Some(Edit::ExpenseCat(c.clone()))) },
                    strong { "{c.name}" }
                    small { if c.limit > 0 { "Limit {finance::format_money(c.limit)} per month" } else { "No limit" } }
                }
            }
            button { class: "option", onclick: move |_| new_cat(true), "Add expense category" }
            h2 { "Income categories" }
            for c in data.income_cats.iter().cloned() {
                button { key: "i{c.id}", class: "option left", onclick: { let c = c.clone(); move |_| st.editor.set(Some(Edit::IncomeCat(c.clone()))) },
                    strong { "{c.name}" }
                }
            }
            button { class: "option", onclick: move |_| new_cat(false), "Add income category" }
        } else {
            h2 { if expense { "Expenses" } else { "Income" } }
            if count == 0 { p { class: "muted box", "Nothing recorded this month." } }
            else {
                table { class: "tbl",
                    thead { tr { th { "Name" } th { "Amount" } } }
                    tbody {
                        for e in list.into_iter().take(shown()) {
                            EntryRow { key: "{e.id}", cat: data.category_name(expense, e.category), entry: e, expense: expense }
                        }
                    }
                }
            }
            if count > shown() { button { class: "option", onclick: move |_| shown += 40, "Show more" } }
        }
        h2 { "Reports (PDF)" }
        button { class: "option", onclick: move |_| export(st, ReportKind::LastMonth), "Export last month finance report" }
        button { class: "option", onclick: move |_| export(st, ReportKind::LastYear), "Export last year finance report" }
        p { class: "muted", "Reports are made on this phone, with no internet, and include total savings." }
    }
}

#[component]
fn EntryRow(entry: Entry, expense: bool, cat: String) -> Element {
    let mut st = use_context::<State>();
    let e = entry.clone();
    let d: Date = entry.date;
    rsx! {
        tr {
            td {
                button { class: "title", onclick: move |_| st.editor.set(Some(if expense { Edit::Expense(e.clone()) } else { Edit::Income(e.clone()) })),
                    strong { "{entry.title}" }
                    small { "{d.short()} · {cat}" }
                }
            }
            td { class: if expense { "exp" } else { "inc" }, "{finance::format_money(entry.amount)}" }
        }
    }
}
