//! Money charts for the Insights page. Every chart has text values or a table too.
use crate::domain::{
    date::Date,
    finance::{self, Level, MoneyBucket},
    stats::{range, Period},
};
use crate::state::State;
use dioxus::prelude::*;

const W: f64 = 320.0;
const H: f64 = 140.0;

fn note(l: Level) -> &'static str {
    match l {
        Level::Ok => "",
        Level::Yellow => " · Near limit",
        Level::Red => " · Limit reached",
    }
}

fn compact(c: i64) -> String {
    let v = c as f64 / 100.0;
    if v.abs() >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if v.abs() >= 1_000.0 {
        format!("{:.1}k", v / 1_000.0)
    } else {
        format!("{v:.0}")
    }
}

#[component]
fn IncomeExpenseColumns(buckets: Vec<MoneyBucket>) -> Element {
    let max = buckets
        .iter()
        .map(|b| b.income.max(b.expense))
        .max()
        .unwrap_or(0)
        .max(1);
    let step = W / buckets.len().max(1) as f64;
    let bw = (step * 0.34).max(1.5);
    let every = if buckets.len() > 14 { 5 } else { 1 };
    let top = compact(max);
    let bars: Vec<(f64, f64, f64, f64, f64, String)> = buckets
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let x = i as f64 * step + step * 0.12;
            let hi = b.income as f64 / max as f64 * (H - 16.0);
            let he = b.expense as f64 / max as f64 * (H - 16.0);
            let label = if i % every == 0 {
                b.label.clone()
            } else {
                String::new()
            };
            (x, hi, he, H - hi, H - he, label)
        })
        .collect();
    rsx! {
        svg { class: "chart", width: "100%", view_box: "0 0 {W} {H + 14.0}", "role": "img", "aria-label": "Income and expenses per period",
            text { x: "0", y: "9", "{top}" }
            line { class: "grid", x1: "0", y1: "{H}", x2: "{W}", y2: "{H}" }
            for (x, hi, he, yi, ye, label) in bars {
                rect { class: "inc", x: "{x}", y: "{yi}", width: "{bw}", height: "{hi}" }
                rect { class: "exp", x: "{x + bw}", y: "{ye}", width: "{bw}", height: "{he}" }
                text { x: "{x}", y: "{H + 12.0}", "{label}" }
            }
        }
    }
}

#[component]
fn SavingsLine(buckets: Vec<MoneyBucket>) -> Element {
    let vals: Vec<i64> = buckets.iter().map(|b| b.savings()).collect();
    let max = vals.iter().copied().max().unwrap_or(0).max(0);
    let min = vals.iter().copied().min().unwrap_or(0).min(0);
    let span = (max - min).max(1) as f64;
    let y = |v: i64| 8.0 + (max - v) as f64 / span * (H - 16.0);
    let step = W / vals.len().max(1) as f64;
    let pts: Vec<(f64, f64)> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| (i as f64 * step + step / 2.0, y(*v)))
        .collect();
    let line = pts
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let zero = y(0);
    let (hi, lo) = (compact(max), compact(min));
    rsx! {
        svg { class: "chart", width: "100%", view_box: "0 0 {W} {H}", "role": "img", "aria-label": "Savings per period",
            line { class: "grid", x1: "0", y1: "{zero}", x2: "{W}", y2: "{zero}" }
            polyline { class: "trend", points: "{line}" }
            for (x, yy) in pts { circle { class: "dotp", cx: "{x}", cy: "{yy}", r: "2.5" } }
            text { x: "0", y: "9", "{hi}" }
            text { x: "0", y: "{H - 2.0}", "{lo}" }
        }
    }
}

#[component]
fn CategoryBars(rows: Vec<(String, i64)>, expense: bool) -> Element {
    let total: i64 = rows.iter().map(|r| r.1).sum();
    let max = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1);
    rsx! {
        if rows.is_empty() { p { class: "muted", "Nothing recorded in this period." } }
        for (name, v) in rows {
            p { class: "split", span { "{name}" } span { "{finance::format_money(v)} · {v * 100 / total.max(1)}%" } }
            div { class: "bar", div { class: if expense { "fill exp" } else { "fill inc" }, style: "width: {v * 100 / max}%" } }
        }
    }
}

#[component]
pub fn MoneyBody(period: Period, anchor: Date) -> Element {
    let st = use_context::<State>();
    let mut table = use_signal(|| false);
    let data = st.data.read().clone();
    let (from, to) = range(period, anchor, data.settings.week_start);
    let income = finance::total(&data.incomes, from, to);
    let spent = finance::total(&data.expenses, from, to);
    let saved = income - spent;
    let rate = finance::savings_rate(income, spent).map_or("–".to_string(), |r| format!("{r}%"));
    let buckets = finance::buckets(&data, period, anchor);
    let pick = |exp: bool| {
        finance::by_category(data.entries(exp), data.cats(exp), from, to)
            .into_iter()
            .map(|(_, n, v)| (n, v))
            .collect::<Vec<_>>()
    };
    let (exp_rows, inc_rows) = (pick(true), pick(false));
    let budgets: Vec<_> = finance::budget_rows(&data, anchor.year, anchor.month)
        .into_iter()
        .filter(|r| r.limit > 0)
        .collect();
    rsx! {
        div { class: "tiles",
            div { b { class: "inc", "{finance::format_money(income)}" } "income" }
            div { b { class: "exp", "{finance::format_money(spent)}" } "expenses" }
            div { b { "{finance::format_money(saved)}" } "total savings" }
            div { b { "{rate}" } "savings rate" }
        }
        h2 { "Income and expenses" }
        p { class: "legend", span { class: "k inc" } "Income " span { class: "k exp" } "Expenses" }
        IncomeExpenseColumns { buckets: buckets.clone() }
        h2 { "Savings" }
        SavingsLine { buckets: buckets.clone() }
        h2 { "Expenses by category" }
        CategoryBars { rows: exp_rows, expense: true }
        h2 { "Income by category" }
        CategoryBars { rows: inc_rows, expense: false }
        h2 { "Monthly limits in {anchor.month_name()} {anchor.year}" }
        if budgets.is_empty() { p { class: "muted", "No expense category has a limit." } }
        for r in budgets {
            div { key: "{r.id}", class: match r.level { Level::Ok => "box", Level::Yellow => "box lvl1", Level::Red => "box lvl2" },
                p { class: "split", strong { "{r.name}" } span { "{finance::format_money(r.spent)} / {finance::format_money(r.limit)}" } }
                div { class: "bar", div { style: "width: {r.percent.unwrap_or(0).min(100)}%" } }
                small { "{r.percent.unwrap_or(0)}% used" {note(r.level)} }
            }
        }
        button { class: "option", onclick: move |_| table.toggle(), if table() { "Hide table" } else { "Show table" } }
        if table() {
            table {
                tr { th { "When" } th { "Income" } th { "Expenses" } th { "Savings" } }
                for b in buckets.iter() {
                    tr { td { "{b.detail}" } td { "{finance::format_money(b.income)}" } td { "{finance::format_money(b.expense)}" } td { "{finance::format_money(b.savings())}" } }
                }
            }
        }
    }
}
