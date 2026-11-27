//! Expands a task into dated occurrences.

use std::collections::BTreeMap;

use crate::date::{Date, DateTime};
use crate::model::{AppData, Repeat, Status, Task};

/// Upper bound on one task's occurrences in a single query (about 13 years daily).
const MAX_PER_QUERY: usize = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occurrence {
    pub task_id: u64,
    pub due: DateTime,
    pub status: Status,
    pub completed: Option<DateTime>,
}

impl Occurrence {
    pub fn is_done(&self) -> bool {
        self.status == Status::Done
    }
    pub fn is_overdue(&self, now: DateTime) -> bool {
        !self.is_done() && self.due < now
    }
}

impl Task {
    /// Dates of the current schedule within `from..=to`.
    fn scheduled(&self, from: Date, to: Date) -> Vec<Date> {
        let anchor = self.deadline.date;
        if self.repeat == Repeat::Never {
            return if (from..=to).contains(&anchor) { vec![anchor] } else { Vec::new() };
        }
        let lo = from.max(anchor).max(self.generated_from);
        let mut out = Vec::new();
        if lo > to {
            return out;
        }
        match self.repeat {
            Repeat::Never => {}
            Repeat::Daily => {
                let (first, last) = (lo.to_days(), to.to_days());
                out.extend((first..=last).take(MAX_PER_QUERY).map(Date::from_days));
            }
            Repeat::Monthly | Repeat::Yearly => {
                let step: i64 = if self.repeat == Repeat::Monthly { 1 } else { 12 };
                let months = i64::from(lo.year() - anchor.year()) * 12 + i64::from(lo.month())
                    - i64::from(anchor.month());
                // Always computed from the anchor, so 31 Jan -> 28 Feb -> 31 Mar.
                let mut n = (months / step - 1).max(0);
                while out.len() < MAX_PER_QUERY {
                    let Some(date) = anchor.add_months(n * step) else { break };
                    if date > to {
                        break;
                    }
                    if date >= lo {
                        out.push(date);
                    }
                    n += 1;
                }
            }
        }
        out
    }

    /// All occurrences due within `from..=to`, oldest first. Stored records
    /// override the generated schedule.
    pub fn occurrences(&self, from: Date, to: Date) -> Vec<Occurrence> {
        if from > to {
            return Vec::new();
        }
        let mut by_date = BTreeMap::new();
        for date in self.scheduled(from, to) {
            let due = self.deadline.on(date);
            by_date.insert(
                date,
                Occurrence { task_id: self.id, due, status: Status::NotDone, completed: None },
            );
        }
        for (date, r) in self.records.range(from..=to) {
            by_date.insert(
                *date,
                Occurrence {
                    task_id: self.id,
                    due: r.due,
                    status: r.status,
                    completed: r.completed,
                },
            );
        }
        by_date.into_values().collect()
    }

    /// The first occurrence due on or after `date`.
    pub fn next_on_or_after(&self, date: Date) -> Option<Occurrence> {
        let start = match self.repeat {
            Repeat::Never => date,
            _ => date.max(self.deadline.date).max(self.generated_from),
        };
        let span = match self.repeat {
            Repeat::Never => return self.occurrences(date, Date::MAX).into_iter().next(),
            Repeat::Daily => 1,
            Repeat::Monthly => 62,
            Repeat::Yearly => 800,
        };
        // A record before the schedule floor can still be the nearest one.
        if let Some((d, _)) = self.records.range(date..start).next() {
            return self.occurrences(*d, *d).into_iter().next();
        }
        self.occurrences(start, start.add_days(span)).into_iter().next()
    }

    /// The latest occurrence due before `now`.
    pub fn latest_before(&self, now: DateTime) -> Option<Occurrence> {
        let from = match self.repeat {
            Repeat::Never => Date::MIN,
            Repeat::Daily => now.date.add_days(-2),
            Repeat::Monthly => now.date.add_days(-70),
            Repeat::Yearly => now.date.add_days(-800),
        };
        let recent = self.occurrences(from, now.date).into_iter().rev().find(|o| o.due < now);
        recent.or_else(|| {
            let (d, _) = self.records.range(..from).next_back()?;
            self.occurrences(*d, *d).into_iter().next()
        })
    }

    /// The missed occurrence worth showing. For repeating tasks only the latest
    /// one counts, so a daily habit never piles up hundreds of overdue rows.
    pub fn overdue(&self, now: DateTime) -> Option<Occurrence> {
        self.latest_before(now).filter(|o| !o.is_done())
    }

    /// The occurrence that represents the task in lists: today's, else the next
    /// one, else the last one.
    pub fn current(&self, now: DateTime) -> Option<Occurrence> {
        self.next_on_or_after(now.date).or_else(|| self.latest_before(now))
    }
}

impl AppData {
    /// Occurrences of every task within `from..=to`, ordered by deadline.
    pub fn occurrences(&self, from: Date, to: Date) -> Vec<Occurrence> {
        let mut all: Vec<Occurrence> =
            self.tasks.iter().flat_map(|t| t.occurrences(from, to)).collect();
        all.sort_by_key(|o| (o.due, o.task_id));
        all
    }
}
