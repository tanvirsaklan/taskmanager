//! Data and backups written by earlier versions (schemas 1 and 2) must still load.
use taskmanager::domain::{codec, date::Date, model::*};

fn day(s: &str) -> Date {
    Date::parse(s).unwrap()
}

#[test]
fn schema_1_yearly_item_becomes_a_task() {
    let old: &[u8] = &[
        1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
        0, 3, 0, 0, 0, 111, 108, 100, 0, 0, 0, 0, 0, 0, 0, 0, 1, 3, 58, 221, 200, 1, 1, 10, 0, 0,
        0, 58, 221, 200, 1, 1, 0, 0, 0, 56, 81, 0, 0, 2, 1, 58, 221, 200, 1,
    ];
    let d = codec::decode(old).unwrap();
    assert!(d.routines.is_empty());
    let t = &d.tasks[0];
    assert_eq!((t.title.as_str(), t.status), ("old", Status::Done));
    assert_eq!(t.reminder.unwrap().time_string(), "09:20");
    assert_eq!(codec::decode(&codec::encode(&d)).unwrap(), d);
}

#[test]
fn schema_2_splits_into_routines_and_tasks() {
    let old: &[u8] = &[
        2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
        0, 4, 0, 0, 0, 119, 97, 108, 107, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 36, 198, 200, 1, 1, 10,
        0, 0, 0, 58, 221, 200, 1, 2, 0, 0, 0, 53, 81, 0, 0, 2, 1, 201, 203, 200, 1, 54, 81, 0, 0,
        1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 111, 110, 99, 101, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0,
        0, 214, 245, 200, 1, 1, 60, 0, 0, 0, 58, 221, 200, 1, 1, 0, 0, 0, 60, 81, 0, 0, 1, 0,
    ];
    let d = codec::decode(old).unwrap();
    assert_eq!((d.routines.len(), d.tasks.len(), d.next_id), (1, 1, 3));
    let r = &d.routines[0];
    assert_eq!(
        (r.title.as_str(), r.cadence, r.active, r.start),
        ("walk", Cadence::Daily, true, day("2026-12-01"))
    );
    assert_eq!(r.time_string(), "07:00");
    // Only the day that was Done is kept; the On-going day is not a completed check.
    assert_eq!(
        r.done.keys().copied().collect::<Vec<_>>(),
        [day("2026-12-02")]
    );
    let t = &d.tasks[0];
    assert_eq!((t.title.as_str(), t.status), ("once", Status::Ongoing));
    assert_eq!(t.reminder.unwrap().time_string(), "17:30");
    assert_eq!(codec::decode(&codec::encode(&d)).unwrap(), d);
}

#[test]
fn schema_3_without_money_still_loads() {
    // Schema 3 is schema 4 without the four finance counts at the end.
    let now = taskmanager::domain::date::DateTime::parse("2026-12-05", "09:30").unwrap();
    let mut d = AppData::default();
    let mut t = Task::blank(now, now);
    t.title = "t".into();
    d.add_task(t).unwrap();
    let mut bytes = codec::encode(&d);
    bytes.truncate(bytes.len() - 16);
    bytes[0] = 3;
    assert_eq!(codec::decode(&bytes).unwrap(), d);
}
