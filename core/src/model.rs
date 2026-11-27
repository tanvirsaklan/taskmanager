use std::collections::BTreeMap;
use std::fmt;

use crate::date::{Date, DateTime};

pub const MAX_TITLE: usize = 200;
pub const MAX_NOTES: usize = 5_000;
pub const MAX_CATEGORY: usize = 40;
pub const MAX_NAME: usize = 60;
pub const MAX_TASKS: usize = 10_000;
pub const MAX_RECORDS: usize = 20_000;
pub const MAX_REMIND_MINUTES: u32 = 366 * 24 * 60;

macro_rules! simple_enum {
    ($name:ident, default $default:ident { $($variant:ident = $tag:literal => $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            /// Stable byte used in storage and backups. Never renumber.
            pub fn tag(self) -> u8 { match self { $($name::$variant => $tag),+ } }
            pub fn from_tag(tag: u8) -> Option<Self> {
                match tag { $($tag => Some($name::$variant),)+ _ => None }
            }
            pub fn label(self) -> &'static str { match self { $($name::$variant => $label),+ } }
        }

        impl Default for $name {
            fn default() -> Self { $name::$default }
        }
    };
}

simple_enum!(Repeat, default Never {
    Never = 0 => "Once",
    Daily = 1 => "Daily",
    Monthly = 2 => "Monthly",
    Yearly = 3 => "Yearly",
});

simple_enum!(Status, default NotDone {
    NotDone = 0 => "Not done",
    Ongoing = 1 => "Ongoing",
    Done = 2 => "Done",
});

// Declared low to high so that sorting by priority works.
simple_enum!(Priority, default Normal {
    Low = 0 => "Low",
    Normal = 1 => "Normal",
    High = 2 => "High",
});

simple_enum!(ThemePref, default System {
    System = 0 => "System",
    Light = 1 => "Light",
    Dark = 2 => "Dark",
});

/// State of one occurrence of a task. Repeating tasks have one per period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub due: DateTime,
    pub status: Status,
    /// Set exactly when `status` is `Done`.
    pub completed: Option<DateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub notes: String,
    pub category: String,
    pub priority: Priority,
    pub repeat: Repeat,
    /// Deadline of the first occurrence; later ones are derived from it.
    pub deadline: DateTime,
    /// How long before each deadline to remind, if at all.
    pub remind_before: Option<u32>,
    /// The current schedule applies from this date. Earlier history is in `records`.
    pub generated_from: Date,
    pub created: DateTime,
    /// Keyed by due date: at most one occurrence per task per day.
    pub records: BTreeMap<Date, Record>,
}

/// What the editor form produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskDraft {
    pub title: String,
    pub notes: String,
    pub category: String,
    pub priority: Priority,
    pub repeat: Repeat,
    pub deadline: DateTime,
    pub reminder: Option<DateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub theme: ThemePref,
    /// 0 = Monday ... 6 = Sunday.
    pub week_start: u8,
    pub notifications: bool,
    pub deadline_alerts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: String::new(),
            theme: ThemePref::System,
            week_start: 0,
            notifications: true,
            deadline_alerts: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppData {
    pub settings: Settings,
    pub tasks: Vec<Task>,
    pub next_id: u64,
    pub onboarded: bool,
}

impl Default for AppData {
    fn default() -> Self {
        AppData { settings: Settings::default(), tasks: Vec::new(), next_id: 1, onboarded: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskError {
    EmptyTitle,
    TitleTooLong,
    NotesTooLong,
    CategoryTooLong,
    NameTooLong,
    ReminderAfterDeadline,
    ReminderTooEarly,
    TooManyTasks,
    TooMuchHistory,
    NotFound,
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TaskError::EmptyTitle => "Give the task a title.",
            TaskError::TitleTooLong => "The title is too long (200 characters at most).",
            TaskError::NotesTooLong => "The notes are too long (5000 characters at most).",
            TaskError::CategoryTooLong => "The category is too long (40 characters at most).",
            TaskError::NameTooLong => "The name is too long (60 characters at most).",
            TaskError::ReminderAfterDeadline => "The reminder must be at or before the deadline.",
            TaskError::ReminderTooEarly => {
                "The reminder can be at most a year before the deadline."
            }
            TaskError::TooManyTasks => "The task limit has been reached.",
            TaskError::TooMuchHistory => "This task has too much history to change.",
            TaskError::NotFound => "That task no longer exists.",
        })
    }
}

impl std::error::Error for TaskError {}

struct Checked {
    title: String,
    notes: String,
    category: String,
    remind_before: Option<u32>,
}

fn check(draft: &TaskDraft) -> Result<Checked, TaskError> {
    let title = draft.title.trim();
    let notes = draft.notes.trim();
    let category = draft.category.trim();
    if title.is_empty() {
        return Err(TaskError::EmptyTitle);
    }
    if title.chars().count() > MAX_TITLE {
        return Err(TaskError::TitleTooLong);
    }
    if notes.chars().count() > MAX_NOTES {
        return Err(TaskError::NotesTooLong);
    }
    if category.chars().count() > MAX_CATEGORY {
        return Err(TaskError::CategoryTooLong);
    }
    let remind_before = match draft.reminder {
        None => None,
        Some(at) => {
            let before = draft.deadline.to_minutes() - at.to_minutes();
            if before < 0 {
                return Err(TaskError::ReminderAfterDeadline);
            }
            if before > i64::from(MAX_REMIND_MINUTES) {
                return Err(TaskError::ReminderTooEarly);
            }
            Some(before as u32)
        }
    };
    Ok(Checked {
        title: title.to_owned(),
        notes: notes.to_owned(),
        category: category.to_owned(),
        remind_before,
    })
}

/// A new repeating task starts counting from today, even if its anchor is older.
fn schedule_floor(repeat: Repeat, deadline: DateTime, today: Date) -> Date {
    match repeat {
        Repeat::Never => deadline.date,
        _ => deadline.date.max(today),
    }
}

impl AppData {
    pub fn task(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn categories(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| !t.category.is_empty())
            .map(|t| t.category.clone())
            .collect();
        all.sort();
        all.dedup();
        all
    }

    pub fn set_name(&mut self, name: &str) -> Result<(), TaskError> {
        let name = name.trim();
        if name.chars().count() > MAX_NAME {
            return Err(TaskError::NameTooLong);
        }
        self.settings.name = name.to_owned();
        Ok(())
    }

    pub fn add_task(&mut self, draft: &TaskDraft, now: DateTime) -> Result<u64, TaskError> {
        if self.tasks.len() >= MAX_TASKS {
            return Err(TaskError::TooManyTasks);
        }
        let c = check(draft)?;
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(TaskError::TooManyTasks)?;
        self.tasks.push(Task {
            id,
            title: c.title,
            notes: c.notes,
            category: c.category,
            priority: draft.priority,
            repeat: draft.repeat,
            deadline: draft.deadline,
            remind_before: c.remind_before,
            generated_from: schedule_floor(draft.repeat, draft.deadline, now.date),
            created: now,
            records: BTreeMap::new(),
        });
        Ok(id)
    }

    /// Applies an edit. Changing the schedule never rewrites past history: past
    /// occurrences of the old schedule are frozen into records first.
    pub fn update_task(
        &mut self,
        id: u64,
        draft: &TaskDraft,
        now: DateTime,
    ) -> Result<(), TaskError> {
        let c = check(draft)?;
        let task = self.tasks.iter_mut().find(|t| t.id == id).ok_or(TaskError::NotFound)?;
        let today = now.date;

        if task.repeat != draft.repeat || task.deadline != draft.deadline {
            match (task.repeat, draft.repeat) {
                (Repeat::Never, Repeat::Never) => {
                    // Moving a one-off task carries its status along.
                    let old = task.records.remove(&task.deadline.date);
                    task.records.clear();
                    if let Some(record) = old {
                        task.records
                            .insert(draft.deadline.date, Record { due: draft.deadline, ..record });
                    }
                    task.generated_from = draft.deadline.date;
                }
                (old_repeat, new_repeat) => {
                    if old_repeat != Repeat::Never {
                        let yesterday = today.add_days(-1);
                        let past = task.occurrences(task.generated_from, yesterday);
                        if task.records.len() + past.len() > MAX_RECORDS {
                            return Err(TaskError::TooMuchHistory);
                        }
                        for occ in past {
                            task.records.entry(occ.due.date).or_insert(Record {
                                due: occ.due,
                                status: occ.status,
                                completed: occ.completed,
                            });
                        }
                    }
                    // Untouched entries from today on belong to the old schedule.
                    task.records.retain(|date, r| *date < today || r.status != Status::NotDone);
                    task.generated_from = schedule_floor(new_repeat, draft.deadline, today);
                }
            }
        }

        task.title = c.title;
        task.notes = c.notes;
        task.category = c.category;
        task.priority = draft.priority;
        task.repeat = draft.repeat;
        task.deadline = draft.deadline;
        task.remind_before = c.remind_before;
        Ok(())
    }

    pub fn delete_task(&mut self, id: u64) -> Result<(), TaskError> {
        let before = self.tasks.len();
        self.tasks.retain(|t| t.id != id);
        if self.tasks.len() == before {
            Err(TaskError::NotFound)
        } else {
            Ok(())
        }
    }

    /// Flags the occurrence due on `date` as not done, ongoing or done.
    pub fn set_status(
        &mut self,
        id: u64,
        date: Date,
        status: Status,
        now: DateTime,
    ) -> Result<(), TaskError> {
        let task = self.tasks.iter_mut().find(|t| t.id == id).ok_or(TaskError::NotFound)?;
        let occ = task.occurrences(date, date).into_iter().next().ok_or(TaskError::NotFound)?;
        if !task.records.contains_key(&date) && task.records.len() >= MAX_RECORDS {
            return Err(TaskError::TooMuchHistory);
        }
        let completed = match status {
            Status::Done => occ.completed.or(Some(now)),
            _ => None,
        };
        task.records.insert(date, Record { due: occ.due, status, completed });
        Ok(())
    }
}
