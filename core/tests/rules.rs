mod common;
use common::*;
use taskcore::query::{agenda, list, Filter, Sort};
use taskcore::reminders::plan;
use taskcore::stats::{buckets, by_category, streak, trend, Period, Tally};
use taskcore::*;

fn dates(task: &Task, from: &str, to: &str) -> Vec<String> {
    task.occurrences(d(from), d(to)).iter().map(|o| o.due.date.to_string()).collect()
}

#[test]
fn civil_dates_round_trip_every_day() {
    let mut previous = Date::from_days(0);
    assert_eq!(previous, d("1970-01-01"));
    assert_eq!(previous.weekday_name(), "Thu");
    for n in 1..=Date::MAX.to_days() {
        let date = Date::from_days(n);
        assert_eq!(date.to_days(), n);
        assert!(date > previous);
        assert!(Date::parse(&date.to_string()) == Some(date));
        previous = date;
    }
    assert_eq!(d("2026-11-26").weekday_name(), "Thu");
    assert_eq!(d("2026-11-26").week_start(0), d("2026-11-23"));
    assert_eq!(d("2026-11-26").week_start(5), d("2026-11-21"));
    assert_eq!(d("2026-11-21").week_start(5), d("2026-11-21"));
    assert!(Date::parse("2026-02-29").is_none());
    assert!(Date::parse("2026-13-01").is_none());
    assert!(DateTime::parse("2026-01-01", "24:00").is_none());
    let t = dt("2026-03-01 00:10");
    assert_eq!(t.add_minutes(-20), dt("2026-02-28 23:50"));
}

#[test]
fn monthly_clamps_without_drifting() {
    let mut data = AppData::default();
    let id = data
        .add_task(&draft("Rent", Repeat::Monthly, "2026-01-31 10:00"), dt("2026-01-01 08:00"))
        .unwrap();
    assert_eq!(
        dates(data.task(id).unwrap(), "2026-01-01", "2026-05-31"),
        ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30", "2026-05-31"]
    );
    assert_eq!(dates(data.task(id).unwrap(), "2028-02-01", "2028-02-29"), ["2028-02-29"]);
}

#[test]
fn yearly_leap_day() {
    let mut data = AppData::default();
    let id = data
        .add_task(&draft("Leap", Repeat::Yearly, "2028-02-29 10:00"), dt("2028-01-01 08:00"))
        .unwrap();
    assert_eq!(
        dates(data.task(id).unwrap(), "2028-01-01", "2032-12-31"),
        ["2028-02-29", "2029-02-28", "2030-02-28", "2031-02-28", "2032-02-29"]
    );
    let next = data.task(id).unwrap().next_on_or_after(d("2029-03-01")).unwrap();
    assert_eq!(next.due.date, d("2030-02-28"));
}

#[test]
fn daily_history_starts_at_creation() {
    let mut data = AppData::default();
    let id = data
        .add_task(&draft("Walk", Repeat::Daily, "2026-01-01 07:00"), dt("2026-11-24 06:00"))
        .unwrap();
    assert_eq!(
        dates(data.task(id).unwrap(), "2026-11-01", "2026-11-26"),
        ["2026-11-24", "2026-11-25", "2026-11-26"]
    );
}

#[test]
fn each_occurrence_has_its_own_status() {
    let mut data = AppData::default();
    let now = dt("2026-11-24 06:00");
    let id = data.add_task(&draft("Walk", Repeat::Daily, "2026-11-24 07:00"), now).unwrap();
    data.set_status(id, d("2026-11-24"), Status::Done, now).unwrap();
    data.set_status(id, d("2026-11-25"), Status::Ongoing, now).unwrap();
    let occ = data.task(id).unwrap().occurrences(d("2026-11-24"), d("2026-11-26"));
    assert_eq!(
        occ.iter().map(|o| o.status).collect::<Vec<_>>(),
        [Status::Done, Status::Ongoing, Status::NotDone]
    );
    assert_eq!(occ[0].completed, Some(now));
    data.set_status(id, d("2026-11-24"), Status::NotDone, now).unwrap();
    assert_eq!(data.task(id).unwrap().records[&d("2026-11-24")].completed, None);
    assert_eq!(data.set_status(id, d("2026-11-20"), Status::Done, now), Err(TaskError::NotFound));
}

#[test]
fn editing_a_schedule_keeps_history() {
    let mut data = AppData::default();
    let start = dt("2026-11-20 06:00");
    let id = data.add_task(&draft("Walk", Repeat::Daily, "2026-11-20 07:00"), start).unwrap();
    data.set_status(id, d("2026-11-21"), Status::Done, dt("2026-11-21 06:30")).unwrap();
    let now = dt("2026-11-26 12:00");
    data.update_task(id, &draft("Walk", Repeat::Monthly, "2026-12-05 07:00"), now).unwrap();
    let task = data.task(id).unwrap();
    assert_eq!(
        dates(task, "2026-11-01", "2027-01-31"),
        [
            "2026-11-20",
            "2026-11-21",
            "2026-11-22",
            "2026-11-23",
            "2026-11-24",
            "2026-11-25",
            "2026-12-05",
            "2027-01-05"
        ]
    );
    assert_eq!(Tally::of(&task.occurrences(d("2026-11-01"), d("2026-11-30"))).done, 1);
}

#[test]
fn moving_a_one_off_keeps_status_without_duplicates() {
    let mut data = AppData::default();
    let now = dt("2026-11-26 12:00");
    let id = data.add_task(&draft("Report", Repeat::Never, "2026-11-27 17:00"), now).unwrap();
    data.set_status(id, d("2026-11-27"), Status::Ongoing, now).unwrap();
    data.update_task(id, &draft("Report", Repeat::Never, "2026-12-01 17:00"), now).unwrap();
    let all = data.occurrences(Date::MIN, Date::MAX);
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].due, all[0].status), (dt("2026-12-01 17:00"), Status::Ongoing));
}

#[test]
fn validation() {
    let mut data = AppData::default();
    let now = dt("2026-11-26 12:00");
    assert_eq!(
        data.add_task(&draft("   ", Repeat::Never, "2026-11-27 17:00"), now),
        Err(TaskError::EmptyTitle)
    );
    let mut late = draft("x", Repeat::Never, "2026-11-27 17:00");
    late.reminder = Some(dt("2026-11-27 17:01"));
    assert_eq!(data.add_task(&late, now), Err(TaskError::ReminderAfterDeadline));
    late.reminder = Some(dt("2024-11-27 17:00"));
    assert_eq!(data.add_task(&late, now), Err(TaskError::ReminderTooEarly));
    assert!(data.tasks.is_empty());
}

#[test]
fn agenda_shows_one_overdue_row_per_habit() {
    let mut data = AppData::default();
    let created = dt("2026-11-01 06:00");
    data.add_task(&draft("Walk", Repeat::Daily, "2026-11-01 07:00"), created).unwrap();
    data.add_task(&draft("Old", Repeat::Never, "2026-10-01 07:00"), created).unwrap();
    data.add_task(&draft("Later", Repeat::Never, "2026-11-29 07:00"), created).unwrap();
    let a = agenda(&data, dt("2026-11-26 06:00"));
    assert_eq!(a.overdue.len(), 2);
    assert_eq!(a.today.len(), 1);
    assert_eq!(a.upcoming.len(), 8); // seven walks and "Later"
    let a = agenda(&data, dt("2026-11-26 08:00"));
    assert_eq!(a.overdue.len(), 2);
    assert!(a.today.is_empty(), "missed today moves to overdue");
}

#[test]
fn searching_filtering_and_sorting() {
    let mut data = AppData::default();
    let now = dt("2026-11-26 12:00");
    let mut a = draft("Pay electricity bill", Repeat::Monthly, "2026-12-01 10:00");
    a.category = "Home".into();
    a.priority = Priority::High;
    let mut b = draft("Buy milk", Repeat::Never, "2026-11-27 10:00");
    b.notes = "from the corner shop".into();
    let c = draft("Gone", Repeat::Never, "2026-11-01 10:00");
    for t in [&a, &b, &c] {
        data.add_task(t, now).unwrap();
    }
    let titles = |f: &Filter, s: Sort| {
        list(&data, f, s, now)
            .iter()
            .map(|r| data.task(r.occurrence.task_id).unwrap().title.clone())
            .collect::<Vec<_>>()
    };
    let none = Filter::default();
    assert_eq!(titles(&none, Sort::Deadline), ["Gone", "Buy milk", "Pay electricity bill"]);
    assert_eq!(titles(&none, Sort::Priority)[0], "Pay electricity bill");
    let search = Filter { search: "SHOP milk".into(), ..Filter::default() };
    assert_eq!(titles(&search, Sort::Title), ["Buy milk"]);
    let home = Filter { category: Some("Home".into()), ..Filter::default() };
    assert_eq!(titles(&home, Sort::Title), ["Pay electricity bill"]);
    let missed = Filter { overdue_only: true, ..Filter::default() };
    assert_eq!(titles(&missed, Sort::Title), ["Gone"]);
}

#[test]
fn statistics() {
    let mut data = AppData::default();
    let created = dt("2026-11-23 00:00");
    let id = data.add_task(&draft("Walk", Repeat::Daily, "2026-11-23 07:00"), created).unwrap();
    for day in ["2026-11-24", "2026-11-25"] {
        data.set_status(id, d(day), Status::Done, dt(&format!("{day} 06:00"))).unwrap();
    }
    data.set_status(id, d("2026-11-23"), Status::Done, dt("2026-11-23 09:00")).unwrap();
    let week = buckets(&data, Period::Week, d("2026-11-26"), 0);
    assert_eq!(week.len(), 7);
    let total = week
        .iter()
        .fold((0, 0, 0), |a, b| (a.0 + b.tally.done, a.1 + b.tally.total(), a.2 + b.tally.on_time));
    assert_eq!(total, (3, 7, 2));
    assert_eq!(buckets(&data, Period::Month, d("2026-11-26"), 0).len(), 30);
    let year = buckets(&data, Period::Year, d("2026-11-26"), 0);
    assert_eq!(year.len(), 12);
    assert_eq!(year[10].tally.done, 3);
    assert_eq!(year[11].tally.total(), 31);
    let t = trend(&data, Period::Week, d("2026-11-26"), 0, 4);
    assert_eq!(t.len(), 4);
    assert_eq!(t[3].1.percent(), Some(43));
    assert_eq!(t[0].1.percent(), None);
    assert_eq!(by_category(&data, d("2026-11-23"), d("2026-11-29"))[0].0, "Uncategorised");
    assert_eq!(streak(&data, dt("2026-11-26 06:00")), 3);
    assert_eq!(streak(&data, dt("2026-11-27 06:00")), 0);
}

#[test]
fn reminder_plan() {
    let mut data = AppData::default();
    let now = dt("2026-11-26 12:00");
    let mut a = draft("Report", Repeat::Never, "2026-11-27 17:00");
    a.reminder = Some(dt("2026-11-27 16:00"));
    let id = data.add_task(&a, now).unwrap();
    let p = plan(&data, now, 60);
    assert_eq!(
        p.iter().map(|r| r.at).collect::<Vec<_>>(),
        [dt("2026-11-27 16:00"), dt("2026-11-27 17:00")]
    );
    data.set_status(id, d("2026-11-27"), Status::Done, now).unwrap();
    assert!(plan(&data, now, 60).is_empty(), "finished work is not announced");
    data.add_task(&draft("Walk", Repeat::Daily, "2026-11-26 18:00"), now).unwrap();
    let p = plan(&data, now, 60);
    assert_eq!(p.len(), 60);
    assert_eq!(p[0].at, dt("2026-11-26 18:00"));
    assert_eq!(p[59].id, "refresh");
    assert!(p.windows(2).all(|w| w[0].at <= w[1].at));
    data.settings.notifications = false;
    assert!(plan(&data, now, 60).is_empty());
}

#[test]
fn reminders_reach_far_future_and_long_lead_times() {
    let mut data = AppData::default();
    let now = dt("2026-11-26 12:00");
    let mut far = draft("Passport", Repeat::Yearly, "2031-05-01 09:00");
    far.reminder = Some(dt("2031-04-01 09:00"));
    data.add_task(&far, now).unwrap();
    assert_eq!(plan(&data, now, 60)[0].at, dt("2031-04-01 09:00"));
    let mut lead = draft("Daily", Repeat::Daily, "2027-03-01 09:00");
    lead.reminder = Some(dt("2026-12-01 09:00"));
    data.add_task(&lead, now).unwrap();
    assert_eq!(plan(&data, now, 60)[0].at, dt("2026-12-01 09:00"));
}
