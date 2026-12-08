use super::date::Date;
use super::model::{AppData, Status, Task};
use super::routine::{occurrences, streak};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub done: u32,
    pub ongoing: u32,
    pub not_done: u32,
    pub on_time: u32,
}

impl Tally {
    pub fn total(self) -> u32 {
        self.done + self.ongoing + self.not_done
    }
    /// None when nothing was due.
    pub fn percent(self) -> Option<u32> {
        (self.total() > 0).then(|| (self.done * 100 + self.total() / 2) / self.total())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Week,
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Tasks,
    Routines,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub label: String,
    pub detail: String,
    pub from: Date,
    pub tally: Tally,
}

pub fn range(p: Period, anchor: Date, week_start: u32) -> (Date, Date) {
    let (from, next) = match p {
        Period::Week => {
            let s = anchor.week_start(week_start);
            (s, s.add_days(7))
        }
        Period::Month => {
            let s = Date { day: 1, ..anchor };
            (s, s.add_months(1))
        }
        Period::Year => {
            let s = Date {
                month: 1,
                day: 1,
                ..anchor
            };
            (s, s.add_months(12))
        }
    };
    (from, next.and_then(|n| n.add_days(-1)).unwrap_or(anchor))
}

pub fn shift(p: Period, anchor: Date, dir: i64) -> Date {
    match p {
        Period::Week => anchor.add_days(7 * dir),
        Period::Month => anchor.add_months(dir),
        Period::Year => anchor.add_months(12 * dir),
    }
    .unwrap_or(anchor)
}

/// Tasks are counted on their deadline date. Open tasks due in the future are not counted yet.
pub fn tasks_tally<'a>(
    tasks: impl Iterator<Item = &'a Task>,
    from: Date,
    to: Date,
    today: Date,
) -> Tally {
    let mut t = Tally::default();
    for k in tasks.filter(|k| k.deadline.date >= from && k.deadline.date <= to) {
        match k.status {
            Status::Done => {
                t.done += 1;
                if k.completed.is_some_and(|c| c <= k.deadline) {
                    t.on_time += 1;
                }
            }
            _ if k.deadline.date > today => {}
            Status::Ongoing => t.ongoing += 1,
            Status::NotDone => t.not_done += 1,
        }
    }
    t
}

/// Active routines: every scheduled day up to today is either checked or missed.
pub fn routines_tally(data: &AppData, from: Date, to: Date, today: Date) -> Tally {
    let mut t = Tally::default();
    let end = to.min(today);
    if end < from {
        return t;
    }
    for r in data.routines.iter().filter(|r| r.active) {
        for o in occurrences(r, from, end) {
            match o.done {
                Some(c) => {
                    t.done += 1;
                    if c.date <= o.date {
                        t.on_time += 1;
                    }
                }
                None => t.not_done += 1,
            }
        }
    }
    t
}

pub fn tally(data: &AppData, s: Subject, from: Date, to: Date, today: Date) -> Tally {
    match s {
        Subject::Tasks => tasks_tally(data.tasks.iter(), from, to, today),
        Subject::Routines => routines_tally(data, from, to, today),
    }
}

/// Days for a week or month, months for a year.
pub fn buckets(data: &AppData, s: Subject, p: Period, anchor: Date, today: Date) -> Vec<Bucket> {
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
        out.push(Bucket {
            label,
            detail,
            from: d,
            tally: tally(data, s, d, end, today),
        });
        match next {
            Some(n) => d = n,
            None => break,
        }
    }
    out
}

pub fn by_category(data: &AppData, from: Date, to: Date, today: Date) -> Vec<(String, Tally)> {
    let mut names = data.categories();
    names.push(String::new());
    names
        .into_iter()
        .filter_map(|c| {
            let t = tasks_tally(
                data.tasks.iter().filter(|k| k.category == c),
                from,
                to,
                today,
            );
            (t.total() > 0).then(|| {
                (
                    if c.is_empty() {
                        "No category".to_string()
                    } else {
                        c
                    },
                    t,
                )
            })
        })
        .collect()
}

/// One row per active routine: name, tally in the period, current streak.
pub fn routine_rows(
    data: &AppData,
    from: Date,
    to: Date,
    today: Date,
) -> Vec<(String, Tally, u32)> {
    data.routines
        .iter()
        .filter(|r| r.active)
        .filter_map(|r| {
            let one = AppData {
                routines: vec![r.clone()],
                settings: data.settings.clone(),
                next_id: data.next_id,
                ..AppData::default()
            };
            let t = routines_tally(&one, from, to, today);
            (t.total() > 0).then(|| (r.title.clone(), t, streak(r, today)))
        })
        .collect()
}

pub fn best_streak(data: &AppData, today: Date) -> u32 {
    data.routines
        .iter()
        .filter(|r| r.active)
        .map(|r| streak(r, today))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::date::DateTime;
    use crate::domain::model::{Routine, Task};

    #[test]
    fn counts_by_subject() {
        let day = |s: &str| Date::parse(s).unwrap();
        let now = DateTime::parse("2026-12-10", "12:00").unwrap();
        let mut d = AppData::default();
        let mut t = Task::blank(DateTime::parse("2026-12-08", "10:00").unwrap(), now);
        t.title = "a".into();
        let id = d.add_task(t.clone()).unwrap();
        d.set_task_status(
            id,
            Status::Done,
            DateTime::parse("2026-12-08", "09:00").unwrap(),
        )
        .unwrap();
        t.deadline = DateTime::parse("2026-12-09", "10:00").unwrap();
        d.add_task(t.clone()).unwrap();
        t.deadline = DateTime::parse("2026-12-20", "10:00").unwrap(); // future: not counted yet
        d.add_task(t).unwrap();
        let k = tally(
            &d,
            Subject::Tasks,
            day("2026-12-01"),
            day("2026-12-31"),
            day("2026-12-10"),
        );
        assert_eq!(
            (k.done, k.on_time, k.not_done, k.percent()),
            (1, 1, 1, Some(50))
        );
        let mut r = Routine::blank(DateTime::parse("2026-12-08", "08:00").unwrap());
        r.title = "r".into();
        let rid = d.add_routine(r).unwrap();
        d.set_routine_done(rid, day("2026-12-08"), true, now)
            .unwrap();
        let k = tally(
            &d,
            Subject::Routines,
            day("2026-12-01"),
            day("2026-12-31"),
            day("2026-12-10"),
        );
        assert_eq!((k.done, k.not_done), (1, 2));
        assert_eq!(
            tally(
                &AppData::default(),
                Subject::Routines,
                day("2026-12-01"),
                day("2026-12-31"),
                day("2026-12-10")
            )
            .percent(),
            None
        );
        let a = day("2028-02-10");
        assert_eq!(buckets(&d, Subject::Tasks, Period::Week, a, a).len(), 7);
        assert_eq!(
            buckets(&d, Subject::Routines, Period::Month, a, a).len(),
            29
        );
        assert_eq!(buckets(&d, Subject::Tasks, Period::Year, a, a).len(), 12);
        assert_eq!(range(Period::Week, a, 6).0.weekday(), 6);
    }
}
