use super::date::{Date, DateTime};
use super::model::{AppData, Cadence, Routine, Status, Task};

/// Home: tasks still open whose deadline has not passed, nearest deadline first.
pub fn open_tasks(data: &AppData, now: DateTime) -> Vec<Task> {
    let mut v: Vec<Task> = data
        .tasks
        .iter()
        .filter(|t| t.status != Status::Done && t.deadline >= now)
        .cloned()
        .collect();
    v.sort_by_key(|t| (t.deadline, t.id));
    v
}

/// Tasks page: every task with this status, newest deadline first. Text matches title, notes and category.
pub fn tasks_with(data: &AppData, status: Status, text: &str) -> Vec<Task> {
    let q = text.trim().to_lowercase();
    let mut v: Vec<Task> = data
        .tasks
        .iter()
        .filter(|t| t.status == status)
        .filter(|t| {
            q.is_empty()
                || [&t.title, &t.notes, &t.category]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&q))
        })
        .cloned()
        .collect();
    v.sort_by_key(|t| (std::cmp::Reverse(t.deadline), std::cmp::Reverse(t.id)));
    v
}

pub fn overdue_count(data: &AppData, now: DateTime) -> usize {
    data.tasks
        .iter()
        .filter(|t| t.status != Status::Done && t.deadline < now)
        .count()
}

/// Home: active routines that occur today, with whether today's is checked.
pub fn routines_today(data: &AppData, today: Date, only: Option<Cadence>) -> Vec<(Routine, bool)> {
    let mut v: Vec<(Routine, bool)> = data
        .routines
        .iter()
        .filter(|r| r.active && only.is_none_or(|c| r.cadence == c) && r.occurs_on(today))
        .map(|r| (r.clone(), r.done.contains_key(&today)))
        .collect();
    v.sort_by_key(|(r, _)| (r.hour, r.minute, r.id));
    v
}

/// Routines page: active ones first, then inactive, each by time of day.
pub fn routines_of(data: &AppData, cadence: Cadence) -> Vec<Routine> {
    let mut v: Vec<Routine> = data
        .routines
        .iter()
        .filter(|r| r.cadence == cadence)
        .cloned()
        .collect();
    v.sort_by_key(|r| (!r.active, r.hour, r.minute, r.id));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: &str, t: &str) -> DateTime {
        DateTime::parse(day, t).unwrap()
    }

    #[test]
    fn lists_follow_the_rules() {
        let now = at("2026-12-07", "12:00");
        let mut d = AppData::default();
        for (title, dl, status) in [
            ("late", "2026-12-06", Status::NotDone),
            ("soon", "2026-12-08", Status::NotDone),
            ("later", "2026-12-20", Status::Ongoing),
            ("fin", "2026-12-09", Status::Done),
        ] {
            let mut t = Task::blank(at(dl, "09:00"), now);
            t.title = title.into();
            t.status = status;
            d.add_task(t).unwrap();
        }
        let home: Vec<String> = open_tasks(&d, now).into_iter().map(|t| t.title).collect();
        assert_eq!(home, ["soon", "later"]);
        let ongoing = tasks_with(&d, Status::NotDone, "");
        assert_eq!(
            ongoing.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
            ["soon", "late"]
        );
        assert_eq!(overdue_count(&d, now), 1);
        let mut r = Routine::blank(now);
        r.title = "w".into();
        r.cadence = Cadence::Weekly;
        r.weekdays = 1; // Monday; 7 Dec 2026 is a Monday
        d.add_routine(r.clone()).unwrap();
        r.weekdays = 2;
        r.active = false;
        d.add_routine(r).unwrap();
        assert_eq!(routines_today(&d, now.date, None).len(), 1);
        assert_eq!(routines_today(&d, now.date, Some(Cadence::Daily)).len(), 0);
        assert!(routines_of(&d, Cadence::Weekly)[0].active);
    }
}
