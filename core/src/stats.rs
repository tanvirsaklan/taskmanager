//! Goal achievement per week, month and year. A "goal" is one occurrence due in
//! the period; it is achieved when flagged done.

use std::collections::BTreeMap;

use crate::date::{days_in_month, Date, DateTime};
use crate::model::{AppData, Status};
use crate::recurrence::Occurrence;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub done: u32,
    pub ongoing: u32,
    pub not_done: u32,
    /// Done at or before the deadline.
    pub on_time: u32,
}

impl Tally {
    pub fn add(&mut self, o: &Occurrence) {
        match o.status {
            Status::Done => {
                self.done += 1;
                if o.completed.is_some_and(|c| c <= o.due) {
                    self.on_time += 1;
                }
            }
            Status::Ongoing => self.ongoing += 1,
            Status::NotDone => self.not_done += 1,
        }
    }

    pub fn of<'a>(items: impl IntoIterator<Item = &'a Occurrence>) -> Tally {
        let mut t = Tally::default();
        items.into_iter().for_each(|o| t.add(o));
        t
    }

    pub fn total(&self) -> u32 {
        self.done + self.ongoing + self.not_done
    }

    /// Rounded percentage done; `None` when there was nothing to do.
    pub fn percent(&self) -> Option<u32> {
        percent(self.done, self.total())
    }

    pub fn on_time_percent(&self) -> Option<u32> {
        percent(self.on_time, self.done)
    }
}

fn percent(part: u32, whole: u32) -> Option<u32> {
    (whole > 0).then(|| ((u64::from(part) * 100 + u64::from(whole) / 2) / u64::from(whole)) as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    /// Axis label.
    pub label: String,
    /// Full name for the detail line.
    pub title: String,
    pub from: Date,
    pub to: Date,
    pub tally: Tally,
}

impl Period {
    /// First and last day of the period containing `anchor`.
    pub fn range(self, anchor: Date, week_start: u8) -> (Date, Date) {
        let (y, m) = (anchor.year(), anchor.month());
        match self {
            Period::Week => {
                let from = anchor.week_start(week_start);
                (from, from.add_days(6))
            }
            Period::Month => (
                Date::new(y, m, 1).unwrap_or(anchor),
                Date::new(y, m, days_in_month(y, m)).unwrap_or(anchor),
            ),
            Period::Year => {
                (Date::new(y, 1, 1).unwrap_or(anchor), Date::new(y, 12, 31).unwrap_or(anchor))
            }
        }
    }

    /// An anchor date `n` periods away.
    pub fn shift(self, anchor: Date, n: i64) -> Date {
        match self {
            Period::Week => anchor.add_days(7 * n),
            Period::Month => anchor.add_months(n).unwrap_or(anchor),
            Period::Year => anchor.add_months(12 * n).unwrap_or(anchor),
        }
    }

    pub fn title(self, anchor: Date, week_start: u8) -> String {
        let (from, to) = self.range(anchor, week_start);
        match self {
            Period::Week => format!(
                "{} {} – {} {} {}",
                from.day(),
                from.month_name(),
                to.day(),
                to.month_name(),
                to.year()
            ),
            Period::Month => format!("{} {}", from.month_name(), from.year()),
            Period::Year => from.year().to_string(),
        }
    }

    /// Short label used on the trend chart.
    pub fn short_title(self, anchor: Date, week_start: u8) -> String {
        let (from, _) = self.range(anchor, week_start);
        match self {
            Period::Week => format!("{}/{}", from.day(), from.month()),
            Period::Month => from.month_name().to_owned(),
            Period::Year => from.year().to_string(),
        }
    }
}

/// Splits a period into days (week, month) or months (year).
pub fn buckets(data: &AppData, period: Period, anchor: Date, week_start: u8) -> Vec<Bucket> {
    let (from, to) = period.range(anchor, week_start);
    let mut out: Vec<Bucket> = Vec::new();
    if period == Period::Year {
        for m in 1..=12u8 {
            let Some(first) = Date::new(from.year(), m, 1) else { continue };
            let (a, b) = Period::Month.range(first, week_start);
            out.push(Bucket {
                label: first.month_name()[..1].to_owned(),
                title: format!("{} {}", first.month_name(), first.year()),
                from: a,
                to: b,
                tally: Tally::default(),
            });
        }
    } else {
        for d in from.to_days()..=to.to_days() {
            let day = Date::from_days(d);
            let label = if period == Period::Week {
                day.weekday_name().to_owned()
            } else {
                day.day().to_string()
            };
            out.push(Bucket {
                label,
                title: day.short(),
                from: day,
                to: day,
                tally: Tally::default(),
            });
        }
    }
    for o in data.occurrences(from, to) {
        if let Some(b) = out.iter_mut().find(|b| (b.from..=b.to).contains(&o.due.date)) {
            b.tally.add(&o);
        }
    }
    out
}

/// Tallies of the last `count` periods, oldest first, ending at `anchor`.
pub fn trend(
    data: &AppData,
    period: Period,
    anchor: Date,
    week_start: u8,
    count: u32,
) -> Vec<(String, Tally)> {
    (0..count)
        .rev()
        .map(|back| {
            let at = period.shift(anchor, -i64::from(back));
            let (from, to) = period.range(at, week_start);
            let tally = Tally::of(&data.occurrences(from, to));
            (period.short_title(at, week_start), tally)
        })
        .collect()
}

/// Tallies per category, busiest first.
pub fn by_category(data: &AppData, from: Date, to: Date) -> Vec<(String, Tally)> {
    let mut map: BTreeMap<String, Tally> = BTreeMap::new();
    for task in &data.tasks {
        let name = if task.category.is_empty() { "Uncategorised" } else { &task.category };
        for o in task.occurrences(from, to) {
            map.entry(name.to_owned()).or_default().add(&o);
        }
    }
    let mut out: Vec<_> = map.into_iter().collect();
    out.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Consecutive days, up to today, on which everything due was done. Days with
/// nothing due are skipped; an unfinished today does not break the streak.
pub fn streak(data: &AppData, now: DateTime) -> u32 {
    let today = now.date;
    let from = today.add_days(-365);
    let mut days: BTreeMap<Date, bool> = BTreeMap::new();
    for o in data.occurrences(from, today) {
        *days.entry(o.due.date).or_insert(true) &= o.is_done();
    }
    let mut count = 0;
    for (date, all_done) in days.into_iter().rev() {
        if all_done {
            count += 1;
        } else if date != today {
            break;
        }
    }
    count
}
