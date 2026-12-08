//! Money: amounts are whole cents (two decimals), reports by period, and monthly category budgets.
use super::date::{days_in_month, Date};
use super::model::{AppData, Category, Entry, MAX_MONEY};
use super::stats::{range, Period};
use std::collections::BTreeMap;

/// Parses "12", "12.5", "1,234.567" into cents. Digits after the second decimal are dropped
/// (rounded down). Returns None for anything that is not a plain non-negative number.
pub fn parse_money(s: &str) -> Option<i64> {
    let s: String = s
        .trim()
        .chars()
        .filter(|c| *c != ',' && !c.is_whitespace())
        .collect();
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s.as_str(), ""),
    };
    if (whole.is_empty() && frac.is_empty())
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.trim_start_matches('0');
    if whole.len() > 9 {
        return None;
    }
    let units: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut cents: String = frac.chars().take(2).collect();
    while cents.len() < 2 {
        cents.push('0');
    }
    let total = units
        .checked_mul(100)?
        .checked_add(cents.parse::<i64>().ok()?)?;
    (total <= MAX_MONEY).then_some(total)
}

/// "1,234.50", with a minus sign for negative values.
pub fn format_money(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped: Vec<char> = Vec::new();
    for (n, c) in whole.chars().rev().enumerate() {
        if n > 0 && n % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let out: String = grouped.into_iter().rev().collect();
    format!(
        "{}{}.{:02}",
        if cents < 0 { "-" } else { "" },
        out,
        abs % 100
    )
}

/// "1234.50" for filling an input box.
pub fn plain_money(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

pub fn month_bounds(year: i32, month: u32) -> (Date, Date) {
    let last = days_in_month(year, month);
    (
        Date {
            year,
            month,
            day: 1,
        },
        Date {
            year,
            month,
            day: last,
        },
    )
}

pub fn previous_month(year: i32, month: u32) -> (i32, u32) {
    if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

pub fn total(entries: &[Entry], from: Date, to: Date) -> i64 {
    entries
        .iter()
        .filter(|e| e.date >= from && e.date <= to)
        .map(|e| e.amount)
        .sum()
}

/// Totals per category in the period, largest first. Categories without entries are left out.
pub fn by_category(
    entries: &[Entry],
    cats: &[Category],
    from: Date,
    to: Date,
) -> Vec<(u64, String, i64)> {
    let mut v: Vec<(u64, String, i64)> = cats
        .iter()
        .map(|c| {
            (
                c.id,
                c.name.clone(),
                total(
                    &entries
                        .iter()
                        .filter(|e| e.category == c.id)
                        .cloned()
                        .collect::<Vec<_>>(),
                    from,
                    to,
                ),
            )
        })
        .filter(|(_, _, t)| *t > 0)
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    v
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    /// 80% of the monthly limit reached.
    Yellow,
    /// The monthly limit is reached or passed.
    Red,
}

/// A limit of 0 means none. Spending beyond a limit is never blocked.
pub fn level(spent: i64, limit: i64) -> Level {
    if limit <= 0 {
        Level::Ok
    } else if spent >= limit {
        Level::Red
    } else if spent * 100 >= limit * 80 {
        Level::Yellow
    } else {
        Level::Ok
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetRow {
    pub id: u64,
    pub name: String,
    pub limit: i64,
    pub spent: i64,
    /// None without a limit.
    pub percent: Option<u32>,
    pub level: Level,
}

pub fn budget_rows(data: &AppData, year: i32, month: u32) -> Vec<BudgetRow> {
    let (from, to) = month_bounds(year, month);
    let mut v: Vec<BudgetRow> = data
        .expense_cats
        .iter()
        .map(|c| {
            let spent: i64 = data
                .expenses
                .iter()
                .filter(|e| e.category == c.id && e.date >= from && e.date <= to)
                .map(|e| e.amount)
                .sum();
            BudgetRow {
                id: c.id,
                name: c.name.clone(),
                limit: c.limit,
                spent,
                percent: (c.limit > 0).then(|| (spent * 100 / c.limit).min(9_999) as u32),
                level: level(spent, c.limit),
            }
        })
        .collect();
    v.sort_by(|a, b| {
        b.level
            .cmp(&a.level)
            .then_with(|| b.spent.cmp(&a.spent))
            .then_with(|| a.name.cmp(&b.name))
    });
    v
}

/// Level of every expense category this month, used to notice when one gets worse.
pub fn levels(data: &AppData, year: i32, month: u32) -> BTreeMap<u64, Level> {
    budget_rows(data, year, month)
        .into_iter()
        .map(|r| (r.id, r.level))
        .collect()
}

/// Budget rows that have a limit, for alerts.
pub fn finance_rows_for_alerts(data: &AppData, year: i32, month: u32) -> Vec<BudgetRow> {
    budget_rows(data, year, month)
        .into_iter()
        .filter(|r| r.limit > 0)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoneyBucket {
    pub label: String,
    pub detail: String,
    pub from: Date,
    pub income: i64,
    pub expense: i64,
}

impl MoneyBucket {
    pub fn savings(&self) -> i64 {
        self.income - self.expense
    }
}

/// Days for a week or month, months for a year.
pub fn buckets(data: &AppData, p: Period, anchor: Date) -> Vec<MoneyBucket> {
    let (from, to) = range(p, anchor, data.settings.week_start);
    let mut out = Vec::new();
    let mut d = from;
    while d <= to {
        let next = if p == Period::Year {
            d.add_months(1)
        } else {
            d.add_days(1)
        };
        let end = next.and_then(|n| n.add_days(-1)).unwrap_or(to);
        let (label, detail) = match p {
            Period::Week => (d.weekday_name()[..3].to_string(), d.short()),
            Period::Month => (d.day.to_string(), d.short()),
            Period::Year => (
                d.month_name()[..1].to_string(),
                format!("{} {}", d.month_name(), d.year),
            ),
        };
        out.push(MoneyBucket {
            label,
            detail,
            from: d,
            income: total(&data.incomes, d, end),
            expense: total(&data.expenses, d, end),
        });
        match next {
            Some(n) => d = n,
            None => break,
        }
    }
    out
}

/// Savings as a percent of income, None when there was no income.
pub fn savings_rate(income: i64, expense: i64) -> Option<i64> {
    (income > 0).then(|| (income - expense) * 100 / income)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_parsing_floors_to_two_decimals() {
        assert_eq!(parse_money("12"), Some(1200));
        assert_eq!(parse_money("12.5"), Some(1250));
        assert_eq!(parse_money("12.999"), Some(1299));
        assert_eq!(parse_money("1,234.567"), Some(123_456));
        assert_eq!(parse_money(".5"), Some(50));
        assert_eq!(parse_money("0.009"), Some(0));
        assert_eq!(parse_money("999999999.99"), Some(MAX_MONEY));
        for bad in [
            "",
            ".",
            "-5",
            "+5",
            "1.2.3",
            "abc",
            "1e5",
            "1000000000",
            "12,5x",
        ] {
            assert_eq!(parse_money(bad), None, "{bad}");
        }
    }

    #[test]
    fn money_formatting() {
        assert_eq!(format_money(0), "0.00");
        assert_eq!(format_money(5), "0.05");
        assert_eq!(format_money(123_456), "1,234.56");
        assert_eq!(format_money(-100_000_000), "-1,000,000.00");
        assert_eq!(plain_money(123_456), "1234.56");
        assert_eq!(parse_money(&plain_money(98_765)), Some(98_765));
    }

    #[test]
    fn budget_levels_never_block() {
        assert_eq!(level(7_999, 10_000), Level::Ok);
        assert_eq!(level(8_000, 10_000), Level::Yellow);
        assert_eq!(level(9_999, 10_000), Level::Yellow);
        assert_eq!(level(10_000, 10_000), Level::Red);
        assert_eq!(level(50_000, 0), Level::Ok);
        let mut d = AppData::default();
        let food = d
            .add_category(
                true,
                Category {
                    id: 0,
                    name: "Food".into(),
                    limit: 10_000,
                },
            )
            .unwrap();
        let day = Date::parse("2026-12-05").unwrap();
        let mut e = Entry::blank(day, food);
        e.title = "lunch".into();
        e.amount = 8_000;
        d.add_entry(true, e.clone()).unwrap();
        assert_eq!(levels(&d, 2026, 12)[&food], Level::Yellow);
        // Another month does not count.
        assert_eq!(levels(&d, 2026, 11)[&food], Level::Ok);
        // Going over the limit is allowed.
        e.amount = 9_000;
        d.add_entry(true, e).unwrap();
        let row = &budget_rows(&d, 2026, 12)[0];
        assert_eq!(
            (row.spent, row.level, row.percent),
            (17_000, Level::Red, Some(170))
        );
    }

    #[test]
    fn categories_and_entries_are_checked() {
        let mut d = AppData::default();
        let cat = |n: &str, l: i64| Category {
            id: 0,
            name: n.into(),
            limit: l,
        };
        let a = d.add_category(false, cat("Salary", 0)).unwrap();
        assert_eq!(
            d.add_category(false, cat(" salary ", 0)),
            Err(crate::domain::model::TaskError::Duplicate)
        );
        assert!(d.add_category(false, cat("Gifts", 5)).is_err());
        assert!(d.add_category(true, cat("Rent", -1)).is_err());
        // The same name may exist as an expense category.
        assert!(d.add_category(true, cat("Salary", 100)).is_ok());
        let day = Date::parse("2026-12-05").unwrap();
        let mut e = Entry::blank(day, a);
        e.title = "job".into();
        assert!(d.add_entry(false, e.clone()).is_err()); // no amount
        e.amount = 100;
        e.category = 9_999;
        assert!(d.add_entry(false, e.clone()).is_err()); // unknown category
        e.category = a;
        let id = d.add_entry(false, e).unwrap();
        assert_eq!(
            d.delete_category(false, a),
            Err(crate::domain::model::TaskError::InUse)
        );
        d.delete_entry(false, id);
        assert!(d.delete_category(false, a).is_ok());
    }

    #[test]
    fn buckets_cover_the_period() {
        let mut d = AppData::default();
        let c = d
            .add_category(
                false,
                Category {
                    id: 0,
                    name: "Pay".into(),
                    limit: 0,
                },
            )
            .unwrap();
        let mut e = Entry::blank(Date::parse("2028-02-29").unwrap(), c);
        e.title = "x".into();
        e.amount = 1_000;
        d.add_entry(false, e).unwrap();
        let a = Date::parse("2028-02-10").unwrap();
        assert_eq!(buckets(&d, Period::Month, a).len(), 29);
        assert_eq!(buckets(&d, Period::Year, a).len(), 12);
        assert_eq!(buckets(&d, Period::Month, a)[28].income, 1_000);
        assert_eq!(savings_rate(1_000, 250), Some(75));
        assert_eq!(savings_rate(0, 250), None);
    }
}
