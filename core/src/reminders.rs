//! Decides which on-device notifications should be pending.

use crate::date::{Date, DateTime};
use crate::model::{AppData, Repeat, Task};

/// iOS keeps at most 64 pending local notifications per app.
pub const IOS_LIMIT: usize = 60;
/// Android allows more; stay well below the per-app alarm cap of 500.
pub const ANDROID_LIMIT: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// Stable identifier, so rescheduling replaces rather than duplicates.
    pub id: String,
    pub at: DateTime,
    pub title: String,
    pub body: String,
}

fn upcoming(task: &Task, now: DateTime, deadline_alerts: bool, limit: usize) -> Vec<Reminder> {
    let before = task.remind_before.map(i64::from);
    let lead_days = before.unwrap_or(0) / 1440 + 1;
    let horizon = match task.repeat {
        Repeat::Never => Date::MAX,
        Repeat::Daily => now.date.add_days(limit as i64 + lead_days + 1),
        Repeat::Monthly => now.date.add_days(800),
        Repeat::Yearly => now.date.add_days(1500),
    };
    let from = match task.repeat {
        Repeat::Never => now.date,
        _ => now.date.max(task.generated_from),
    };
    // A future-dated schedule must still be reached.
    let horizon = horizon.max(from.add_days(lead_days + 62));

    let mut out = Vec::new();
    for occ in task.occurrences(now.date, horizon) {
        if occ.is_done() {
            continue;
        }
        let day = occ.due.date;
        let when = format!("{} at {}", day.short(), occ.due.time_string());
        if let Some(minutes) = before {
            let at = occ.due.add_minutes(-minutes);
            // A reminder at the deadline itself is covered by the deadline alert.
            if at > now && !(minutes == 0 && deadline_alerts) {
                out.push(Reminder {
                    id: format!("{}-{}-r", task.id, day),
                    at,
                    title: task.title.clone(),
                    body: format!("Reminder: due {when}"),
                });
            }
        }
        if deadline_alerts && occ.due > now {
            out.push(Reminder {
                id: format!("{}-{}-d", task.id, day),
                at: occ.due,
                title: task.title.clone(),
                body: format!("Deadline reached: {when}"),
            });
        }
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    out.truncate(limit + 1);
    out
}

/// The next `limit` notifications across all tasks. When more exist, the last
/// slot asks the user to open the app so the schedule can be topped up.
pub fn plan(data: &AppData, now: DateTime, limit: usize) -> Vec<Reminder> {
    if !data.settings.notifications || limit == 0 {
        return Vec::new();
    }
    let mut all: Vec<Reminder> = data
        .tasks
        .iter()
        .flat_map(|t| upcoming(t, now, data.settings.deadline_alerts, limit))
        .collect();
    all.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    if all.len() > limit {
        let at = all[limit - 1].at;
        all.truncate(limit - 1);
        all.push(Reminder {
            id: "refresh".to_owned(),
            at,
            title: "Keep your reminders coming".to_owned(),
            body: "Open Task Manager to schedule the next reminders.".to_owned(),
        });
    }
    all
}
