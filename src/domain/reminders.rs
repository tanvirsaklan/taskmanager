use super::date::DateTime;
use super::model::{AppData, Status};

pub const MAX_ALERTS: usize = 60;
pub const MAX_MISSED_DAYS: i64 = 31;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub id: i32,
    pub at: DateTime,
    pub title: String,
    pub body: String,
}

fn alert_id(item: u64, at: DateTime, kind: u8) -> i32 {
    let mut b = item.to_le_bytes().to_vec();
    b.extend_from_slice(&at.to_minutes().to_le_bytes());
    b.push(kind);
    (super::crc32::crc32(&b) & 0x7fff_ffff) as i32
}

/// Task reminders, task deadlines and routine times with `after < at <= until`, oldest first.
/// Finished tasks, checked routines and inactive routines are skipped.
pub fn between(data: &AppData, after: DateTime, until: DateTime) -> Vec<Alert> {
    let mut out = Vec::new();
    for t in data.tasks.iter().filter(|t| t.status != Status::Done) {
        let when = format!("{} {}", t.deadline.date.short(), t.deadline.time_string());
        if let Some(r) = t.reminder.filter(|r| *r > after && *r <= until) {
            out.push(Alert {
                id: alert_id(t.id, r, 0),
                at: r,
                title: t.title.clone(),
                body: format!("Reminder. Due {when}"),
            });
        }
        if t.deadline > after && t.deadline <= until {
            out.push(Alert {
                id: alert_id(t.id, t.deadline, 1),
                at: t.deadline,
                title: t.title.clone(),
                body: format!("Deadline now: {when}"),
            });
        }
    }
    for r in data.routines.iter().filter(|r| r.active) {
        let mut d = after.date;
        for _ in 0..=(MAX_MISSED_DAYS + 2) {
            if d > until.date {
                break;
            }
            if r.occurs_on(d) && !r.done.contains_key(&d) {
                if let Some(at) =
                    DateTime::new(d, r.hour, r.minute).filter(|at| *at > after && *at <= until)
                {
                    out.push(Alert {
                        id: alert_id(r.id, at, 2),
                        at,
                        title: r.title.clone(),
                        body: format!("Routine, {}", r.summary()),
                    });
                }
            }
            match d.add_days(1) {
                Some(n) => d = n,
                None => break,
            }
        }
    }
    out.sort_by_key(|a| (a.at, a.id));
    out
}

/// Alerts that became due since the last check, limited to the recent past.
pub fn due(data: &AppData, now: DateTime) -> Vec<Alert> {
    let Some(checked) = data.settings.alerts_checked else {
        return Vec::new();
    };
    let floor = now.add_minutes(-MAX_MISSED_DAYS * 1440).unwrap_or(checked);
    let mut v = between(data, checked.max(floor), now);
    if v.len() > MAX_ALERTS {
        v.drain(..v.len() - MAX_ALERTS);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::{Cadence, Routine, Task};

    fn at(day: &str, t: &str) -> DateTime {
        DateTime::parse(day, t).unwrap()
    }

    #[test]
    fn task_alerts_fire_once_and_skip_done() {
        let mut d = AppData::default();
        let mut t = Task::blank(at("2026-12-05", "10:00"), at("2026-12-05", "08:00"));
        t.title = "x".into();
        t.reminder = Some(at("2026-12-05", "09:00"));
        let id = d.add_task(t).unwrap();
        d.settings.alerts_checked = Some(at("2026-12-05", "08:00"));
        assert_eq!(due(&d, at("2026-12-05", "09:00")).len(), 1);
        assert_eq!(due(&d, at("2026-12-05", "10:00")).len(), 2);
        d.settings.alerts_checked = Some(at("2026-12-05", "10:00"));
        assert!(due(&d, at("2026-12-05", "10:00")).is_empty());
        d.settings.alerts_checked = Some(at("2026-12-05", "08:00"));
        d.set_task_status(id, Status::Done, at("2026-12-05", "08:30"))
            .unwrap();
        assert!(due(&d, at("2026-12-05", "10:00")).is_empty());
    }

    #[test]
    fn routine_alerts() {
        let mut d = AppData::default();
        let mut r = Routine::blank(at("2026-12-05", "07:00"));
        r.title = "walk".into();
        r.cadence = Cadence::Daily;
        r.hour = 10;
        let id = d.add_routine(r).unwrap();
        d.settings.alerts_checked = Some(at("2026-12-05", "08:00"));
        assert_eq!(due(&d, at("2026-12-06", "10:00")).len(), 2);
        d.set_routine_done(
            id,
            at("2026-12-05", "00:00").date,
            true,
            at("2026-12-05", "09:00"),
        )
        .unwrap();
        assert_eq!(due(&d, at("2026-12-06", "10:00")).len(), 1);
        d.routines[0].active = false;
        assert!(due(&d, at("2026-12-06", "10:00")).is_empty());
    }
}
