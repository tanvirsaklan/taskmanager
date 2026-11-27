#![allow(dead_code)]
use taskcore::*;

pub fn d(s: &str) -> Date {
    Date::parse(s).unwrap()
}
pub fn dt(s: &str) -> DateTime {
    let (date, time) = s.split_once(' ').unwrap();
    DateTime::parse(date, time).unwrap()
}
pub fn draft(title: &str, repeat: Repeat, deadline: &str) -> TaskDraft {
    TaskDraft {
        title: title.into(),
        notes: String::new(),
        category: String::new(),
        priority: Priority::Normal,
        repeat,
        deadline: dt(deadline),
        reminder: None,
    }
}
