//! Two kinds of items: Tasks (one deadline, one reminder) and Routines (a repeating schedule).
use super::date::{days_in_month, Date, DateTime};
use std::collections::BTreeMap;

pub const MAX_TASKS: usize = 5_000;
pub const MAX_ROUTINES: usize = 1_000;
pub const MAX_TITLE: usize = 120;
pub const MAX_NOTES: usize = 4_000;
pub const MAX_CATEGORY: usize = 40;
pub const MAX_NAME: usize = 60;
pub const MAX_RECORDS: usize = 20_000;

macro_rules! tagged {
    ($name:ident { $($v:ident = $label:literal),+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            pub fn label(self) -> &'static str { match self { $($name::$v => $label),+ } }
            pub fn tag(self) -> u8 { self as u8 }
            pub fn from_tag(t: u8) -> Option<$name> { Self::ALL.get(t as usize).copied() }
        }
    };
}
tagged!(Status { NotDone = "Not done", Ongoing = "On-going", Done = "Done" });
tagged!(Priority { Low = "Low", Normal = "Normal", High = "High" });
tagged!(ThemePref { System = "System", Light = "Light", Dark = "Dark" });
tagged!(Cadence { Daily = "Daily", Weekly = "Weekly", Monthly = "Monthly" });

pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub notes: String,
    pub category: String,
    pub priority: Priority,
    pub deadline: DateTime,
    pub reminder: Option<DateTime>,
    pub created: DateTime,
    pub status: Status,
    pub completed: Option<DateTime>,
}

impl Task {
    pub fn blank(deadline: DateTime, now: DateTime) -> Task {
        Task {
            id: 0,
            title: String::new(),
            notes: String::new(),
            category: String::new(),
            priority: Priority::Normal,
            deadline,
            reminder: None,
            created: now,
            status: Status::NotDone,
            completed: None,
        }
    }
    pub fn validate(&self) -> Result<(), TaskError> {
        check_text(&self.title, &self.notes, &self.category)
    }
}

fn check_text(title: &str, notes: &str, category: &str) -> Result<(), TaskError> {
    if title.trim().is_empty() {
        return Err(TaskError::EmptyTitle);
    }
    if title.chars().count() > MAX_TITLE
        || notes.chars().count() > MAX_NOTES
        || category.chars().count() > MAX_CATEGORY
    {
        return Err(TaskError::TooLong);
    }
    Ok(())
}

/// A routine repeats on a schedule. `weekdays` bit 0 is Monday; `month_days` bit 0 is the 1st.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Routine {
    pub id: u64,
    pub title: String,
    pub notes: String,
    pub cadence: Cadence,
    pub weekdays: u8,
    pub month_days: u32,
    pub hour: u32,
    pub minute: u32,
    pub active: bool,
    pub start: Date,
    pub created: DateTime,
    /// Dates that were checked off, with the time they were checked.
    pub done: BTreeMap<Date, DateTime>,
}

impl Routine {
    pub fn blank(now: DateTime) -> Routine {
        Routine {
            id: 0,
            title: String::new(),
            notes: String::new(),
            cadence: Cadence::Daily,
            weekdays: 1 << now.date.weekday(),
            month_days: 1 << (now.date.day - 1),
            hour: 9,
            minute: 0,
            active: true,
            start: now.date,
            created: now,
            done: BTreeMap::new(),
        }
    }
    pub fn validate(&self) -> Result<(), TaskError> {
        check_text(&self.title, &self.notes, "")?;
        let ok = self.weekdays < 128
            && self.month_days < (1 << 31)
            && self.hour < 24
            && self.minute < 60
            && match self.cadence {
                Cadence::Daily => true,
                Cadence::Weekly => self.weekdays != 0,
                Cadence::Monthly => self.month_days != 0,
            };
        if !ok {
            return Err(TaskError::BadSchedule);
        }
        if self.done.len() > MAX_RECORDS {
            return Err(TaskError::TooMany);
        }
        Ok(())
    }
    /// Monthly dates after a month's end (such as the 31st in April) fall on its last day.
    pub fn occurs_on(&self, d: Date) -> bool {
        if d < self.start {
            return false;
        }
        match self.cadence {
            Cadence::Daily => true,
            Cadence::Weekly => (self.weekdays >> d.weekday()) & 1 == 1,
            Cadence::Monthly => {
                let last = days_in_month(d.year, d.month);
                (self.month_days >> (d.day - 1)) & 1 == 1
                    || (d.day == last && self.month_days >> last != 0)
            }
        }
    }
    pub fn time_string(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
    pub fn summary(&self) -> String {
        let at = self.time_string();
        match self.cadence {
            Cadence::Daily => format!("Every day at {at}"),
            Cadence::Weekly => {
                let days: Vec<&str> = (0..7)
                    .filter(|i| (self.weekdays >> i) & 1 == 1)
                    .map(|i| WEEKDAYS[i])
                    .collect();
                format!("Every {} at {at}", days.join(", "))
            }
            Cadence::Monthly => {
                let days: Vec<String> = (1..=31)
                    .filter(|i| (self.month_days >> (i - 1)) & 1 == 1)
                    .map(|i| i.to_string())
                    .collect();
                format!("Day {} of each month at {at}", days.join(", "))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub theme: ThemePref,
    pub week_start: u32,
    pub notify: bool,
    pub onboarded: bool,
    /// Alerts up to this moment have been handled.
    pub alerts_checked: Option<DateTime>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: String::new(),
            theme: ThemePref::System,
            week_start: 0,
            notify: true,
            onboarded: false,
            alerts_checked: None,
        }
    }
}

/// Tasks and routines share one id counter, so an id is never used twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppData {
    pub tasks: Vec<Task>,
    pub routines: Vec<Routine>,
    pub settings: Settings,
    pub next_id: u64,
}

impl Default for AppData {
    fn default() -> Self {
        AppData {
            tasks: Vec::new(),
            routines: Vec::new(),
            settings: Settings::default(),
            next_id: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskError {
    EmptyTitle,
    TooLong,
    BadSchedule,
    TooMany,
    Missing,
}

impl std::fmt::Display for TaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TaskError::EmptyTitle => "Please enter a title.",
            TaskError::TooLong => "Some text is too long.",
            TaskError::BadSchedule => "Please pick at least one weekday or date.",
            TaskError::TooMany => "The limit has been reached.",
            TaskError::Missing => "That item no longer exists.",
        })
    }
}

impl AppData {
    pub fn categories(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| !t.category.is_empty())
            .map(|t| t.category.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn task(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }
    pub fn routine(&self, id: u64) -> Option<&Routine> {
        self.routines.iter().find(|r| r.id == id)
    }
    fn take_id(&mut self) -> Result<u64, TaskError> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(TaskError::TooMany)?;
        Ok(id)
    }
    pub fn add_task(&mut self, mut t: Task) -> Result<u64, TaskError> {
        t.validate()?;
        if self.tasks.len() >= MAX_TASKS {
            return Err(TaskError::TooMany);
        }
        t.id = self.take_id()?;
        let id = t.id;
        self.tasks.push(t);
        Ok(id)
    }
    pub fn edit_task(&mut self, t: Task) -> Result<(), TaskError> {
        t.validate()?;
        let id = t.id;
        *self
            .tasks
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or(TaskError::Missing)? = t;
        Ok(())
    }
    pub fn delete_task(&mut self, id: u64) {
        self.tasks.retain(|t| t.id != id);
    }
    pub fn set_task_status(
        &mut self,
        id: u64,
        status: Status,
        now: DateTime,
    ) -> Result<(), TaskError> {
        let t = self
            .tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(TaskError::Missing)?;
        t.status = status;
        t.completed = (status == Status::Done).then_some(now);
        Ok(())
    }
    pub fn add_routine(&mut self, mut r: Routine) -> Result<u64, TaskError> {
        r.validate()?;
        if self.routines.len() >= MAX_ROUTINES {
            return Err(TaskError::TooMany);
        }
        r.id = self.take_id()?;
        let id = r.id;
        self.routines.push(r);
        Ok(id)
    }
    pub fn edit_routine(&mut self, r: Routine) -> Result<(), TaskError> {
        r.validate()?;
        let id = r.id;
        *self
            .routines
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or(TaskError::Missing)? = r;
        Ok(())
    }
    pub fn delete_routine(&mut self, id: u64) {
        self.routines.retain(|r| r.id != id);
    }
    pub fn set_routine_done(
        &mut self,
        id: u64,
        date: Date,
        done: bool,
        now: DateTime,
    ) -> Result<(), TaskError> {
        let r = self
            .routines
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or(TaskError::Missing)?;
        if !done {
            r.done.remove(&date);
        } else if r.done.len() >= MAX_RECORDS && !r.done.contains_key(&date) {
            return Err(TaskError::TooMany);
        } else {
            r.done.insert(date, now);
        }
        Ok(())
    }
}
