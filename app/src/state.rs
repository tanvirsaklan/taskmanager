//! Shared application state. Every change is saved before it is shown.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use dioxus::prelude::*;
use taskcore::store::{self, Loaded};
use taskcore::{reminders, AppData, DateTime, TaskError};

use crate::platform::{self, NotifyStatus};

/// What was found on disk at start-up.
#[derive(Clone, PartialEq)]
pub struct Boot {
    dir: PathBuf,
    data: AppData,
    now: DateTime,
    notice: Option<String>,
}

pub fn boot() -> Result<Boot, String> {
    let dir = platform::data_dir()?;
    let now = platform::now()?;
    // Leftovers of an interrupted backup or restore.
    let _ = fs::remove_file(dir.join("import.zip"));
    let _ = fs::remove_dir_all(dir.join("outbox"));
    // A read failure stops here, so existing data can never be overwritten.
    let loaded = store::load(&dir).map_err(|e| format!("Saved tasks could not be read: {e}"))?;
    let (data, notice) = match loaded {
        Loaded::Fresh => (AppData::default(), None),
        Loaded::Ok(data) => (data, None),
        Loaded::Recovered(data) => {
            (data, Some("The latest save was damaged. An earlier copy was recovered.".to_owned()))
        }
        Loaded::Damaged => (
            AppData::default(),
            Some("Saved data was damaged. Restore from an encrypted backup.".to_owned()),
        ),
    };
    Ok(Boot { dir, data, now, notice })
}

#[derive(Clone, Copy)]
pub struct State {
    pub data: Signal<AppData>,
    pub now: Signal<DateTime>,
    pub dir: Signal<PathBuf>,
    pub system_dark: Signal<Option<bool>>,
    pub notify: Signal<NotifyStatus>,
    /// Message id and text.
    pub toast: Signal<Option<(u32, String)>>,
    /// Blocks the screen while long work runs.
    pub busy: Signal<Option<&'static str>>,
    /// `Some(None)` is a new task, `Some(Some(id))` an existing one.
    pub editor: Signal<Option<Option<u64>>>,
}

pub fn use_state_provider(boot: &Boot) -> State {
    let data = use_signal(|| boot.data.clone());
    let now = use_signal(|| boot.now);
    let dir = use_signal(|| boot.dir.clone());
    let system_dark = use_signal(platform::system_dark);
    let notify = use_signal(platform::notification_status);
    let toast = use_signal(|| boot.notice.clone().map(|text| (0, text)));
    let busy = use_signal(|| None);
    let editor = use_signal(|| None);
    use_context_provider(|| State { data, now, dir, system_dark, notify, toast, busy, editor })
}

impl State {
    pub fn say(self, text: impl Into<String>) {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let mut toast = self.toast;
        toast.set(Some((NEXT.fetch_add(1, Ordering::Relaxed), text.into())));
    }

    /// Applies a change, saves it and reschedules notifications.
    pub fn change<T>(self, apply: impl FnOnce(&mut AppData) -> Result<T, TaskError>) -> Option<T> {
        let mut next = self.data.peek().clone();
        match apply(&mut next) {
            Ok(value) => self.replace(next).then_some(value),
            Err(error) => {
                self.say(error.to_string());
                None
            }
        }
    }

    /// Saves `next` and makes it current. Nothing changes if saving fails.
    pub fn replace(self, next: AppData) -> bool {
        let dir = self.dir.peek().clone();
        let now = *self.now.peek();
        if let Err(error) = store::save(&dir, &next, now) {
            self.say(format!("Could not save: {error}"));
            return false;
        }
        let mut data = self.data;
        data.set(next);
        self.resync();
        true
    }

    pub fn resync(self) {
        let now = *self.now.peek();
        let plan = reminders::plan(&self.data.peek(), now, platform::REMINDER_LIMIT);
        if let Err(error) = platform::sync_notifications(&plan) {
            self.say(format!("Notifications could not be scheduled: {error}"));
        }
    }

    /// Asks for notification permission if it is wanted and still missing.
    pub fn ensure_permission(self) {
        let wanted = self.data.peek().settings.notifications;
        let permission = self.notify.peek().permission.clone();
        if wanted && permission != "granted" && permission != "unsupported" {
            if let Err(error) = platform::request_notifications() {
                self.say(error);
            }
        }
    }

    /// Runs every few seconds: clock, system theme and permission changes.
    pub fn tick(self) {
        let mut resync = false;
        if let Ok(time) = platform::now() {
            let old = *self.now.peek();
            if time != old {
                let mut now = self.now;
                now.set(time);
                // A new day, or the app was suspended: top up the schedule.
                resync = time.date != old.date || (time.to_minutes() - old.to_minutes()).abs() > 1;
            }
        }
        let dark = platform::system_dark();
        let old_dark = *self.system_dark.peek();
        if dark != old_dark {
            let mut system_dark = self.system_dark;
            system_dark.set(dark);
        }
        let status = platform::notification_status();
        let changed = *self.notify.peek() != status;
        if changed {
            resync |= status.permission == "granted";
            let mut notify = self.notify;
            notify.set(status);
        }
        if resync {
            self.resync();
        }
    }
}
