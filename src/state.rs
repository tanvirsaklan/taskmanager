use crate::domain::{
    date::{Date, DateTime},
    model::*,
    reminders::{self, Alert},
    store,
};
use crate::platform::{self, NotifyStatus};
use dioxus::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boot {
    Loading,
    Ready,
    Damaged,
    Failed,
}

/// What the editor sheet is showing.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Task(Task),
    Routine(Routine),
}

#[derive(Clone, Copy)]
pub struct State {
    pub data: Signal<AppData>,
    pub now: Signal<DateTime>,
    pub boot: Signal<Boot>,
    pub dir: Signal<PathBuf>,
    pub notify: Signal<NotifyStatus>,
    pub toast: Signal<Option<String>>,
    pub busy: Signal<bool>,
    pub editor: Signal<Option<Edit>>,
    pub missed: Signal<Vec<Alert>>,
}

pub fn use_state_provider() -> State {
    let epoch = DateTime {
        date: Date {
            year: 1970,
            month: 1,
            day: 1,
        },
        hour: 0,
        minute: 0,
    };
    let st = State {
        data: use_signal(AppData::default),
        now: use_signal(|| epoch),
        boot: use_signal(|| Boot::Loading),
        dir: use_signal(PathBuf::new),
        notify: use_signal(|| NotifyStatus::Unsupported),
        toast: use_signal(|| None),
        busy: use_signal(|| false),
        editor: use_signal(|| None),
        missed: use_signal(Vec::new),
    };
    use_context_provider(|| st);
    use_future(move || run(st));
    st
}

async fn run(mut st: State) {
    let (Ok(dir), Ok(now)) = (platform::data_dir(), platform::now().await) else {
        st.boot.set(Boot::Failed);
        return;
    };
    st.now.set(now);
    st.dir.set(dir.clone());
    match store::load(&dir) {
        store::Load::Fresh => st.boot.set(Boot::Ready),
        store::Load::Ok(d) => {
            st.data.set(d);
            st.boot.set(Boot::Ready)
        }
        store::Load::Recovered(d) => {
            st.data.set(d);
            st.say("Your data was recovered from the safety copy.");
            st.boot.set(Boot::Ready)
        }
        store::Load::Damaged => st.boot.set(Boot::Damaged),
    }
    let mut first = true;
    let mut ticks = 0u32;
    loop {
        if let Ok(n) = platform::now().await {
            if *st.now.peek() != n {
                st.now.set(n);
            }
        }
        let status = platform::notification_status();
        if *st.notify.peek() != status {
            st.notify.set(status);
        }
        if *st.boot.peek() == Boot::Ready && ticks % 6 == 0 {
            st.deliver(first);
            first = false;
        }
        ticks = ticks.wrapping_add(1);
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}

impl State {
    pub fn say(mut self, msg: impl Into<String>) {
        self.toast.set(Some(msg.into()));
    }

    fn write(mut self, d: AppData) -> bool {
        if store::save(&self.dir.peek(), &d).is_err() {
            self.say("Could not save. Check the free space on your phone.");
            return false;
        }
        self.data.set(d);
        true
    }

    /// Every change to the data goes through here.
    pub fn apply(self, f: impl FnOnce(&mut AppData) -> Result<(), TaskError>) -> bool {
        // Send anything already due first, so moving the watermark cannot lose it.
        self.deliver(false);
        let mut d = self.data.peek().clone();
        if let Err(e) = f(&mut d) {
            self.say(e.to_string());
            return false;
        }
        d.settings.alerts_checked = Some(*self.now.peek());
        self.write(d)
    }

    /// Shows alerts that became due. `reopened` also lists them as missed.
    pub fn deliver(mut self, reopened: bool) {
        let now = *self.now.peek();
        let d = self.data.peek().clone();
        if !d.settings.onboarded {
            return;
        }
        let due = reminders::due(&d, now);
        if due.is_empty() && d.settings.alerts_checked.is_some() {
            return;
        }
        let mut next = d.clone();
        next.settings.alerts_checked = Some(now);
        // Move the watermark first so a failed save cannot repeat alerts every tick.
        if !self.write(next) {
            return;
        }
        if d.settings.notify {
            for a in due.iter().rev().take(5) {
                let _ = platform::show_notification(a.id, &a.title, &a.body);
            }
        }
        // After a start, or after Android paused the app, list what is late.
        let late = now.add_minutes(-2).unwrap_or(now);
        if due.iter().any(|a| reopened || a.at < late) {
            self.missed.set(due);
        }
    }

    pub fn replace_all(mut self, mut d: AppData) -> bool {
        d.settings.onboarded = true;
        d.settings.alerts_checked = Some(*self.now.peek());
        let ok = self.write(d);
        if ok {
            self.missed.set(Vec::new());
            self.boot.set(Boot::Ready);
        }
        ok
    }
}
