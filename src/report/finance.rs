//! The finance report: summary, graphs, category tables, every entry, and an analysis.
use super::pdf::{fit, text_width, Col, Doc, Rgb, BLACK, CONTENT_W, GREY, MARGIN};
use crate::domain::date::{days_in_month, Date};
use crate::domain::finance::{self, Level, MoneyBucket};
use crate::domain::model::{AppData, Entry};
use crate::domain::stats::Period;

const INCOME: Rgb = (0.11, 0.50, 0.62);
const EXPENSE: Rgb = (0.64, 0.23, 0.55);
const GOOD: Rgb = (0.12, 0.54, 0.30);
const BAD: Rgb = (0.70, 0.15, 0.12);
const WARN: Rgb = (0.85, 0.55, 0.0);
/// A report lists every entry up to this many per table.
const MAX_ROWS: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    LastMonth,
    LastYear,
}

struct Span {
    from: Date,
    to: Date,
    title: String,
    file: String,
    year: bool,
    prev_from: Date,
    prev_to: Date,
    prev_title: String,
}

fn span(kind: ReportKind, today: Date) -> Span {
    match kind {
        ReportKind::LastMonth => {
            let (y, m) = finance::previous_month(today.year, today.month);
            let (from, to) = finance::month_bounds(y, m);
            let (py, pm) = finance::previous_month(y, m);
            let (prev_from, prev_to) = finance::month_bounds(py, pm);
            let name = |d: Date| format!("{} {}", d.month_name(), d.year);
            Span {
                from,
                to,
                title: name(from),
                file: format!("finance-report-{y}-{m:02}.pdf"),
                year: false,
                prev_from,
                prev_to,
                prev_title: name(prev_from),
            }
        }
        ReportKind::LastYear => {
            let y = today.year - 1;
            let d = |year: i32, month: u32, day: u32| Date { year, month, day };
            Span {
                from: d(y, 1, 1),
                to: d(y, 12, 31),
                title: y.to_string(),
                file: format!("finance-report-{y}.pdf"),
                year: true,
                prev_from: d(y - 1, 1, 1),
                prev_to: d(y - 1, 12, 31),
                prev_title: (y - 1).to_string(),
            }
        }
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn money(c: i64) -> String {
    finance::format_money(c)
}

fn share(part: i64, total: i64) -> String {
    if total <= 0 {
        "-".to_string()
    } else {
        format!("{:.1}%", part as f64 * 100.0 / total as f64)
    }
}

fn change(cur: i64, prev: i64) -> String {
    if prev == 0 {
        "n/a".to_string()
    } else {
        format!(
            "{:+.1}%",
            (cur - prev) as f64 * 100.0 / prev.unsigned_abs() as f64
        )
    }
}

fn center(doc: &mut Doc, x_mid: f64, y: f64, size: f64, color: Rgb, s: &str) {
    let w = text_width(s, size, false);
    doc.text_at(x_mid - w / 2.0, y, size, false, color, s);
}

fn legend(doc: &mut Doc, items: &[(Rgb, &str)]) {
    let y = doc.y + 10.0;
    let mut x = MARGIN;
    for (c, label) in items {
        doc.rect(x, y - 7.0, 8.0, 8.0, *c);
        doc.text_at(x + 12.0, y, 8.0, false, BLACK, label);
        x += 24.0 + text_width(label, 8.0, false);
    }
    doc.y += 18.0;
}

/// Income and expense columns side by side for every day or month.
fn grouped_bars(doc: &mut Doc, buckets: &[MoneyBucket], every: usize) {
    let h = 120.0;
    doc.ensure(h + 50.0);
    legend(doc, &[(INCOME, "Income"), (EXPENSE, "Expenses")]);
    let left = MARGIN + 56.0;
    let w = CONTENT_W - 56.0;
    let top = doc.y + 6.0;
    let base = top + h;
    let max = buckets
        .iter()
        .map(|b| b.income.max(b.expense))
        .max()
        .unwrap_or(0)
        .max(1);
    doc.line(left, top, left + w, top, 0.4, super::pdf::RULE);
    doc.line(left, base, left + w, base, 0.8, GREY);
    doc.text_right(left - 4.0, top + 3.0, 7.0, false, GREY, &money(max));
    doc.text_right(left - 4.0, base + 3.0, 7.0, false, GREY, "0.00");
    let slot = w / buckets.len().max(1) as f64;
    let bar = (slot * 0.38).min(14.0);
    for (i, b) in buckets.iter().enumerate() {
        let mid = left + slot * (i as f64 + 0.5);
        let hi = b.income as f64 / max as f64 * h;
        let he = b.expense as f64 / max as f64 * h;
        doc.rect(mid - bar - 0.4, base - hi, bar, hi, INCOME);
        doc.rect(mid + 0.4, base - he, bar, he, EXPENSE);
        if i % every == 0 {
            center(doc, mid, base + 10.0, 7.0, GREY, &b.label);
        }
    }
    doc.y = base + 20.0;
}

/// Savings (income minus expenses) for every day or month; negative bars hang below the line.
fn savings_bars(doc: &mut Doc, buckets: &[MoneyBucket], every: usize) {
    let h = 100.0;
    doc.ensure(h + 50.0);
    legend(doc, &[(GOOD, "Saved"), (BAD, "Spent more than earned")]);
    let left = MARGIN + 56.0;
    let w = CONTENT_W - 56.0;
    let top = doc.y + 6.0;
    let max = buckets
        .iter()
        .map(|b| b.savings())
        .max()
        .unwrap_or(0)
        .max(0);
    let min = buckets
        .iter()
        .map(|b| b.savings())
        .min()
        .unwrap_or(0)
        .min(0);
    let span = (max - min).max(1) as f64;
    let zero = top + max as f64 / span * h;
    doc.line(left, top, left + w, top, 0.4, super::pdf::RULE);
    doc.line(left, top + h, left + w, top + h, 0.4, super::pdf::RULE);
    doc.line(left, zero, left + w, zero, 0.8, GREY);
    doc.text_right(left - 4.0, top + 3.0, 7.0, false, GREY, &money(max));
    if min < 0 {
        doc.text_right(left - 4.0, top + h + 3.0, 7.0, false, GREY, &money(min));
    }
    let slot = w / buckets.len().max(1) as f64;
    let bar = (slot * 0.6).min(18.0);
    for (i, b) in buckets.iter().enumerate() {
        let mid = left + slot * (i as f64 + 0.5);
        let s = b.savings();
        let hh = s.unsigned_abs() as f64 / span * h;
        if s >= 0 {
            doc.rect(mid - bar / 2.0, zero - hh, bar, hh, GOOD);
        } else {
            doc.rect(mid - bar / 2.0, zero, bar, hh, BAD);
        }
        if i % every == 0 {
            center(doc, mid, top + h + 10.0, 7.0, GREY, &b.label);
        }
    }
    doc.y = top + h + 20.0;
}

struct BarRow {
    label: String,
    amount: i64,
    note: String,
    color: Rgb,
}

fn category_bars(doc: &mut Doc, rows: &[BarRow], total: i64) {
    let max = rows.iter().map(|r| r.amount).max().unwrap_or(0).max(1);
    for r in rows {
        doc.ensure(16.0);
        let base = doc.y + 11.0;
        doc.text_at(
            MARGIN,
            base,
            8.5,
            false,
            BLACK,
            &fit(&r.label, 8.5, false, 118.0),
        );
        let w = r.amount as f64 / max as f64 * 190.0;
        doc.rect(MARGIN + 124.0, doc.y + 2.0, w, 10.0, r.color);
        let text = format!("{} ({}){}", money(r.amount), share(r.amount, total), r.note);
        doc.text_at(MARGIN + 124.0 + w + 6.0, base, 8.0, false, BLACK, &text);
        doc.y += 16.0;
    }
    doc.gap(6.0);
}

fn in_span(entries: &[Entry], from: Date, to: Date) -> Vec<&Entry> {
    let mut v: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.date >= from && e.date <= to)
        .collect();
    v.sort_by_key(|e| (e.date, e.id));
    v
}

fn entry_table(
    doc: &mut Doc,
    data: &AppData,
    expense: bool,
    entries: &[&Entry],
    name_col: &'static str,
) {
    let cols = [
        Col {
            title: "Date",
            width: 56.0,
            right: false,
        },
        Col {
            title: name_col,
            width: 130.0,
            right: false,
        },
        Col {
            title: "Category",
            width: 95.0,
            right: false,
        },
        Col {
            title: "Amount",
            width: 72.0,
            right: true,
        },
        Col {
            title: "Note",
            width: CONTENT_W - 353.0,
            right: false,
        },
    ];
    let rows: Vec<Vec<String>> = entries
        .iter()
        .take(MAX_ROWS)
        .map(|e| {
            vec![
                e.date.to_string(),
                e.title.clone(),
                data.category_name(expense, e.category),
                money(e.amount),
                e.note.clone(),
            ]
        })
        .collect();
    let sum: i64 = entries.iter().map(|e| e.amount).sum();
    if rows.is_empty() {
        doc.paragraph("No entries were recorded in this period.", 9.0);
        return;
    }
    doc.table(
        &cols,
        &rows,
        Some(vec![
            "Total".into(),
            count(entries.len(), "entry", "entries"),
            String::new(),
            money(sum),
            String::new(),
        ]),
    );
    if entries.len() > MAX_ROWS {
        doc.paragraph(
            &format!("{} more entries are not listed.", entries.len() - MAX_ROWS),
            8.5,
        );
    }
}

fn months_over(data: &AppData, year: i32) -> Vec<(String, u32, u32)> {
    data.expense_cats
        .iter()
        .filter(|c| c.limit > 0)
        .map(|c| {
            let (mut red, mut yellow) = (0, 0);
            for m in 1..=12 {
                let (f, t) = finance::month_bounds(year, m);
                let spent: i64 = data
                    .expenses
                    .iter()
                    .filter(|e| e.category == c.id && e.date >= f && e.date <= t)
                    .map(|e| e.amount)
                    .sum();
                match finance::level(spent, c.limit) {
                    Level::Red => red += 1,
                    Level::Yellow => yellow += 1,
                    Level::Ok => {}
                }
            }
            (c.name.clone(), red, yellow)
        })
        .collect()
}

fn rose_fell(label: &str, cur: i64, prev: i64) -> String {
    let d = cur - prev;
    if d == 0 {
        format!("{label} did not change")
    } else {
        format!(
            "{label} {} by {} ({})",
            if d > 0 { "rose" } else { "fell" },
            money(d.abs()),
            change(cur, prev)
        )
    }
}

/// Builds the PDF for last month or last year, relative to `today`. Returns the file name and bytes.
pub fn build(data: &AppData, kind: ReportKind, today: Date) -> Result<(String, Vec<u8>), String> {
    let sp = span(kind, today);
    if sp.from.year < 1970 {
        return Err("The phone's date is out of range.".to_string());
    }
    let incomes = in_span(&data.incomes, sp.from, sp.to);
    let expenses = in_span(&data.expenses, sp.from, sp.to);
    let income: i64 = incomes.iter().map(|e| e.amount).sum();
    let spent: i64 = expenses.iter().map(|e| e.amount).sum();
    let savings = income - spent;
    let rate = finance::savings_rate(income, spent);
    let rate_text = rate.map_or("n/a".to_string(), |r| format!("{r}%"));
    let (period, every) = if sp.year {
        (Period::Year, 1)
    } else {
        (Period::Month, 2)
    };
    let buckets = finance::buckets(data, period, sp.from);
    let exp_cats = finance::by_category(&data.expenses, &data.expense_cats, sp.from, sp.to);
    let inc_cats = finance::by_category(&data.incomes, &data.income_cats, sp.from, sp.to);
    let prev_income = finance::total(&data.incomes, sp.prev_from, sp.prev_to);
    let prev_spent = finance::total(&data.expenses, sp.prev_from, sp.prev_to);
    let budget = if sp.year {
        Vec::new()
    } else {
        finance::budget_rows(data, sp.from.year, sp.from.month)
    };
    let over_year = if sp.year {
        months_over(data, sp.from.year)
    } else {
        Vec::new()
    };

    let mut doc = Doc::new();
    // Title and summary.
    doc.y += 20.0;
    doc.text_at(MARGIN, doc.y, 22.0, true, BLACK, "Finance report");
    doc.y += 20.0;
    doc.text_at(MARGIN, doc.y, 13.0, false, BLACK, &sp.title);
    doc.y += 14.0;
    let who = if data.settings.name.trim().is_empty() {
        String::new()
    } else {
        format!("Prepared for {}. ", data.settings.name.trim())
    };
    doc.text_at(
        MARGIN,
        doc.y,
        8.5,
        false,
        GREY,
        &format!("{who}Created {today}. Amounts are in your own currency, to two decimals."),
    );
    doc.y += 12.0;
    let two = [
        Col {
            title: "Summary",
            width: 260.0,
            right: false,
        },
        Col {
            title: "Amount",
            width: 140.0,
            right: true,
        },
    ];
    doc.table(
        &two,
        &[
            vec!["Total income".into(), money(income)],
            vec!["Total expenses".into(), money(spent)],
            vec![
                "Total savings (income minus expenses)".into(),
                money(savings),
            ],
            vec![
                "Savings rate (savings as a share of income)".into(),
                rate_text.clone(),
            ],
        ],
        None,
    );

    // Graphs.
    doc.heading(
        if sp.year {
            "Income and expenses by month"
        } else {
            "Income and expenses by day"
        },
        12.0,
    );
    grouped_bars(&mut doc, &buckets, every);
    doc.heading(
        if sp.year {
            "Savings by month"
        } else {
            "Savings by day"
        },
        12.0,
    );
    savings_bars(&mut doc, &buckets, every);
    doc.heading("Expenses by category", 12.0);
    if exp_cats.is_empty() {
        doc.paragraph("No expenses were recorded in this period.", 9.0);
    }
    let rows: Vec<BarRow> = exp_cats
        .iter()
        .map(|(id, name, amount)| {
            let row = budget.iter().find(|b| b.id == *id);
            let (color, note) = match row.map(|b| (b.level, b.percent)) {
                Some((Level::Red, Some(p))) => (BAD, format!(" - limit reached, {p}% used")),
                Some((Level::Yellow, Some(p))) => (WARN, format!(" - near limit, {p}% used")),
                Some((_, Some(p))) => (EXPENSE, format!(" - {p}% of limit")),
                _ => (EXPENSE, String::new()),
            };
            BarRow {
                label: name.clone(),
                amount: *amount,
                note,
                color,
            }
        })
        .collect();
    category_bars(&mut doc, &rows, spent);
    doc.heading("Income by category", 12.0);
    if inc_cats.is_empty() {
        doc.paragraph("No income was recorded in this period.", 9.0);
    }
    let rows: Vec<BarRow> = inc_cats
        .iter()
        .map(|(_, name, amount)| BarRow {
            label: name.clone(),
            amount: *amount,
            note: String::new(),
            color: INCOME,
        })
        .collect();
    category_bars(&mut doc, &rows, income);

    // Category tables.
    doc.heading("Expense categories", 12.0);
    if sp.year {
        let cols = [
            Col {
                title: "Category",
                width: 150.0,
                right: false,
            },
            Col {
                title: "Total",
                width: 85.0,
                right: true,
            },
            Col {
                title: "Share",
                width: 55.0,
                right: true,
            },
            Col {
                title: "Limit/month",
                width: 85.0,
                right: true,
            },
            Col {
                title: "80%+ months",
                width: 70.0,
                right: true,
            },
            Col {
                title: "Limit months",
                width: CONTENT_W - 445.0,
                right: true,
            },
        ];
        let rows: Vec<Vec<String>> = data
            .expense_cats
            .iter()
            .filter_map(|c| {
                let t = exp_cats.iter().find(|x| x.0 == c.id).map_or(0, |x| x.2);
                let o = over_year.iter().find(|x| x.0 == c.name);
                (t > 0 || c.limit > 0).then(|| {
                    vec![
                        c.name.clone(),
                        money(t),
                        share(t, spent),
                        if c.limit > 0 {
                            money(c.limit)
                        } else {
                            "none".into()
                        },
                        o.map_or("-".into(), |o| o.2.to_string()),
                        o.map_or("-".into(), |o| o.1.to_string()),
                    ]
                })
            })
            .collect();
        if rows.is_empty() {
            doc.paragraph("No expense categories.", 9.0)
        } else {
            doc.table(
                &cols,
                &rows,
                Some(vec![
                    "Total".into(),
                    money(spent),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ]),
            )
        }
    } else {
        let cols = [
            Col {
                title: "Category",
                width: 150.0,
                right: false,
            },
            Col {
                title: "Total",
                width: 85.0,
                right: true,
            },
            Col {
                title: "Share",
                width: 55.0,
                right: true,
            },
            Col {
                title: "Monthly limit",
                width: 85.0,
                right: true,
            },
            Col {
                title: "Used",
                width: 45.0,
                right: true,
            },
            Col {
                title: "Status",
                width: CONTENT_W - 420.0,
                right: false,
            },
        ];
        let rows: Vec<Vec<String>> = budget
            .iter()
            .filter(|b| b.spent > 0 || b.limit > 0)
            .map(|b| {
                vec![
                    b.name.clone(),
                    money(b.spent),
                    share(b.spent, spent),
                    if b.limit > 0 {
                        money(b.limit)
                    } else {
                        "none".into()
                    },
                    b.percent.map_or("-".into(), |p| format!("{p}%")),
                    match b.level {
                        Level::Red => "Limit reached".into(),
                        Level::Yellow => "80% reached".into(),
                        Level::Ok => String::new(),
                    },
                ]
            })
            .collect();
        if rows.is_empty() {
            doc.paragraph("No expense categories.", 9.0)
        } else {
            doc.table(
                &cols,
                &rows,
                Some(vec![
                    "Total".into(),
                    money(spent),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ]),
            )
        }
    }
    doc.heading("Income categories", 12.0);
    let cols = [
        Col {
            title: "Category",
            width: 220.0,
            right: false,
        },
        Col {
            title: "Total",
            width: 100.0,
            right: true,
        },
        Col {
            title: "Share",
            width: 80.0,
            right: true,
        },
    ];
    let rows: Vec<Vec<String>> = inc_cats
        .iter()
        .map(|(_, n, t)| vec![n.clone(), money(*t), share(*t, income)])
        .collect();
    if rows.is_empty() {
        doc.paragraph("No income categories used.", 9.0)
    } else {
        doc.table(
            &cols,
            &rows,
            Some(vec!["Total".into(), money(income), String::new()]),
        )
    }

    if sp.year {
        doc.heading("Month by month", 12.0);
        let cols = [
            Col {
                title: "Month",
                width: 140.0,
                right: false,
            },
            Col {
                title: "Income",
                width: 110.0,
                right: true,
            },
            Col {
                title: "Expenses",
                width: 110.0,
                right: true,
            },
            Col {
                title: "Savings",
                width: 110.0,
                right: true,
            },
        ];
        let rows: Vec<Vec<String>> = buckets
            .iter()
            .map(|b| {
                vec![
                    b.detail.clone(),
                    money(b.income),
                    money(b.expense),
                    money(b.savings()),
                ]
            })
            .collect();
        doc.table(
            &cols,
            &rows,
            Some(vec![
                "Year".into(),
                money(income),
                money(spent),
                money(savings),
            ]),
        );
    }

    // Every entry.
    doc.heading("All income", 12.0);
    entry_table(&mut doc, data, false, &incomes, "Source");
    doc.heading("All expenses", 12.0);
    entry_table(&mut doc, data, true, &expenses, "Name");

    // Analysis: a table, then a paragraph.
    doc.heading("Analysis", 14.0);
    let days = if sp.year {
        365
    } else {
        i64::from(days_in_month(sp.from.year, sp.from.month))
    };
    let mut facts: Vec<Vec<String>> = vec![
        vec!["Total income".into(), money(income)],
        vec!["Total expenses".into(), money(spent)],
        vec!["Total savings".into(), money(savings)],
        vec!["Savings rate".into(), rate_text],
        vec![
            "Income entries / expense entries".into(),
            format!("{} / {}", incomes.len(), expenses.len()),
        ],
    ];
    facts.push(if sp.year {
        vec!["Average expenses per month".into(), money(spent / 12)]
    } else {
        vec!["Average expenses per day".into(), money(spent / days)]
    });
    if let Some((_, n, t)) = exp_cats.first() {
        facts.push(vec![
            "Largest expense category".into(),
            format!("{n}: {} ({})", money(*t), share(*t, spent)),
        ]);
    }
    if let Some(e) = expenses
        .iter()
        .max_by(|a, b| a.amount.cmp(&b.amount).then(b.date.cmp(&a.date)))
    {
        facts.push(vec![
            "Largest single expense".into(),
            format!("{} on {}: {}", e.title, e.date, money(e.amount)),
        ]);
    }
    if let Some((_, n, t)) = inc_cats.first() {
        facts.push(vec![
            "Largest income category".into(),
            format!("{n}: {} ({})", money(*t), share(*t, income)),
        ]);
    }
    if let Some(e) = incomes
        .iter()
        .max_by(|a, b| a.amount.cmp(&b.amount).then(b.date.cmp(&a.date)))
    {
        facts.push(vec![
            "Largest single income".into(),
            format!("{} on {}: {}", e.title, e.date, money(e.amount)),
        ]);
    }
    let prev_savings = prev_income - prev_spent;
    facts.push(vec![
        format!("Income in {}", sp.prev_title),
        format!(
            "{} (change {})",
            money(prev_income),
            change(income, prev_income)
        ),
    ]);
    facts.push(vec![
        format!("Expenses in {}", sp.prev_title),
        format!(
            "{} (change {})",
            money(prev_spent),
            change(spent, prev_spent)
        ),
    ]);
    facts.push(vec![
        format!("Savings in {}", sp.prev_title),
        format!(
            "{} (change {})",
            money(prev_savings),
            change(savings, prev_savings)
        ),
    ]);
    if sp.year {
        let red: u32 = over_year.iter().map(|o| o.1).sum();
        let yellow: u32 = over_year.iter().map(|o| o.2).sum();
        facts.push(vec![
            "Category-months at or over the limit".into(),
            red.to_string(),
        ]);
        facts.push(vec![
            "Category-months at 80% to 99%".into(),
            yellow.to_string(),
        ]);
    } else {
        facts.push(vec![
            "Categories at or over the limit".into(),
            budget
                .iter()
                .filter(|b| b.level == Level::Red)
                .count()
                .to_string(),
        ]);
        facts.push(vec![
            "Categories at 80% to 99%".into(),
            budget
                .iter()
                .filter(|b| b.level == Level::Yellow)
                .count()
                .to_string(),
        ]);
    }
    let cols = [
        Col {
            title: "Measure",
            width: 190.0,
            right: false,
        },
        Col {
            title: "Value",
            width: CONTENT_W - 190.0,
            right: false,
        },
    ];
    doc.table(&cols, &facts, None);

    let mut text: Vec<String> = Vec::new();
    if incomes.is_empty() && expenses.is_empty() {
        text.push(format!(
            "No income or expenses were recorded for {}.",
            sp.title
        ));
    } else {
        let mut p = format!(
            "During {} you recorded {} totalling {} and {} totalling {}. ",
            sp.title,
            count(incomes.len(), "income entry", "income entries"),
            money(income),
            count(expenses.len(), "expense entry", "expense entries"),
            money(spent)
        );
        if savings >= 0 {
            p += &format!("Total savings were {}", money(savings));
            p += &rate.map_or(".".to_string(), |r| format!(", which is {r}% of income."));
        } else {
            p += &format!(
                "Spending was higher than income by {}, so total savings were negative ({}).",
                money(-savings),
                money(savings)
            );
        }
        text.push(p);
        if !exp_cats.is_empty() {
            let mut p = format!(
                "The largest expense category was {}, at {} ({} of all expenses)",
                exp_cats[0].1,
                money(exp_cats[0].2),
                share(exp_cats[0].2, spent)
            );
            let rest: Vec<String> = exp_cats
                .iter()
                .skip(1)
                .take(2)
                .map(|(_, n, t)| format!("{n} ({})", money(*t)))
                .collect();
            if !rest.is_empty() {
                p += &format!(", followed by {}", rest.join(" and "));
            }
            p += ".";
            if let Some((_, n, t)) = inc_cats.first() {
                p += &format!(
                    " The largest source of income was {n}, at {} ({} of all income).",
                    money(*t),
                    share(*t, income)
                );
            }
            text.push(p);
        }
        if prev_income > 0 || prev_spent > 0 {
            text.push(format!(
                "Compared with {}, {}, {}, and {} (from {} to {}).",
                sp.prev_title,
                rose_fell("income", income, prev_income),
                rose_fell("expenses", spent, prev_spent),
                rose_fell("savings", savings, prev_savings),
                money(prev_savings),
                money(savings)
            ));
        } else {
            text.push(format!(
                "Nothing was recorded for {}, so there is no earlier period to compare with.",
                sp.prev_title
            ));
        }
        let has_limits = data.expense_cats.iter().any(|c| c.limit > 0);
        if !has_limits {
            text.push("No monthly category limits are set.".to_string());
        } else if sp.year {
            let red: u32 = over_year.iter().map(|o| o.1).sum();
            let yellow: u32 = over_year.iter().map(|o| o.2).sum();
            let worst = over_year.iter().filter(|o| o.1 > 0).max_by_key(|o| o.1);
            let mut p = format!("Measured against the monthly limits that are set now, categories reached or passed their limit in {red} category-months and were at 80% to 99% in {yellow} more.");
            if let Some(w) = worst {
                p += &format!(" {} reached its limit most often ({} months).", w.0, w.1);
            }
            text.push(p);
        } else {
            let names = |l: Level| {
                budget
                    .iter()
                    .filter(|b| b.level == l)
                    .map(|b| format!("{} ({} of {})", b.name, money(b.spent), money(b.limit)))
                    .collect::<Vec<_>>()
            };
            let (over, near) = (names(Level::Red), names(Level::Yellow));
            let mut p = String::new();
            if !over.is_empty() {
                p += &format!("At or over the monthly limit: {}. ", over.join(", "));
            }
            if !near.is_empty() {
                p += &format!(
                    "Close to the monthly limit (80% or more): {}. ",
                    near.join(", ")
                );
            }
            if p.is_empty() {
                p = "No expense category reached 80% of its monthly limit. ".to_string();
            }
            text.push(p + "Limits only warn; they never stop an expense from being added.");
        }
    }
    for p in text {
        doc.paragraph(&p, 9.5);
    }
    Ok((sp.file, doc.finish(&format!("Finance report {}", sp.title))))
}
