//! Finding tasks: the Today agenda and the searchable list.

use crate::date::DateTime;
use crate::model::{AppData, Priority, Repeat, Status};
use crate::recurrence::Occurrence;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub search: String,
    pub status: Option<Status>,
    pub repeat: Option<Repeat>,
    pub priority: Option<Priority>,
    pub category: Option<String>,
    pub overdue_only: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Deadline,
    Priority,
    Title,
    Newest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub occurrence: Occurrence,
    pub overdue: bool,
}

/// One row per matching task.
pub fn list(data: &AppData, filter: &Filter, sort: Sort, now: DateTime) -> Vec<Row> {
    let needle = filter.search.trim().to_lowercase();
    let mut rows = Vec::new();
    for task in &data.tasks {
        let words = format!("{}\n{}\n{}", task.title, task.notes, task.category).to_lowercase();
        if !needle.split_whitespace().all(|w| words.contains(w))
            || filter.repeat.is_some_and(|r| r != task.repeat)
            || filter.priority.is_some_and(|p| p != task.priority)
            || filter.category.as_ref().is_some_and(|c| *c != task.category)
        {
            continue;
        }
        let missed = task.overdue(now);
        let shown = if filter.overdue_only { missed } else { task.current(now) };
        let Some(occurrence) = shown else { continue };
        if filter.status.is_some_and(|s| s != occurrence.status) {
            continue;
        }
        rows.push((task, Row { occurrence, overdue: missed.is_some() }));
    }
    rows.sort_by(|(a, x), (b, y)| {
        let by_due = x.occurrence.due.cmp(&y.occurrence.due).then(a.id.cmp(&b.id));
        match sort {
            Sort::Deadline => by_due,
            Sort::Priority => b.priority.cmp(&a.priority).then(by_due),
            Sort::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()).then(by_due),
            Sort::Newest => b.created.cmp(&a.created).then(b.id.cmp(&a.id)),
        }
    });
    rows.into_iter().map(|(_, row)| row).collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Agenda {
    /// Missed deadlines from earlier days and earlier today.
    pub overdue: Vec<Occurrence>,
    /// Still ahead today, plus everything finished that was due today.
    pub today: Vec<Occurrence>,
    /// The following seven days.
    pub upcoming: Vec<Occurrence>,
}

pub fn agenda(data: &AppData, now: DateTime) -> Agenda {
    let today = now.date;
    let mut agenda = Agenda {
        overdue: data.tasks.iter().filter_map(|t| t.overdue(now)).collect(),
        ..Agenda::default()
    };
    agenda.overdue.sort_by_key(|o| (o.due, o.task_id));
    agenda.today =
        data.occurrences(today, today).into_iter().filter(|o| !o.is_overdue(now)).collect();
    if today < crate::date::Date::MAX {
        agenda.upcoming = data.occurrences(today.add_days(1), today.add_days(7));
    }
    agenda
}
