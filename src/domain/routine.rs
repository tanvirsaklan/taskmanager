//! Occurrences, streaks and statistics of routines.
use super::date::{Date, DateTime};
use super::model::Routine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occ {
    pub date: Date,
    pub done: Option<DateTime>,
}

/// Occurrences with `from <= date <= to`, capped so a huge range cannot hang the app.
pub fn occurrences(r: &Routine, from: Date, to: Date) -> Vec<Occ> {
    let mut out = Vec::new();
    let mut d = from.max(r.start);
    for _ in 0..4_000 {
        if d > to {
            break;
        }
        if r.occurs_on(d) {
            out.push(Occ {
                date: d,
                done: r.done.get(&d).copied(),
            });
        }
        match d.add_days(1) {
            Some(n) => d = n,
            None => break,
        }
    }
    out
}

/// Occurrences done in a row, ending today. A not yet checked occurrence today does not break it.
pub fn streak(r: &Routine, today: Date) -> u32 {
    let mut n = 0;
    let mut d = today;
    for _ in 0..3_660 {
        if d < r.start {
            break;
        }
        if r.occurs_on(d) {
            if r.done.contains_key(&d) {
                n += 1;
            } else if d != today {
                break;
            }
        }
        match d.add_days(-1) {
            Some(p) => d = p,
            None => break,
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::{Cadence, Routine};

    fn day(s: &str) -> Date {
        Date::parse(s).unwrap()
    }
    fn routine(c: Cadence, start: &str) -> Routine {
        let now = DateTime::parse(start, "08:00").unwrap();
        let mut r = Routine::blank(now);
        r.title = "r".into();
        r.cadence = c;
        r
    }
    fn dates(r: &Routine, a: &str, b: &str) -> Vec<String> {
        occurrences(r, day(a), day(b))
            .iter()
            .map(|o| o.date.to_string())
            .collect()
    }

    #[test]
    fn daily_weekly_monthly() {
        assert_eq!(
            dates(
                &routine(Cadence::Daily, "2026-12-01"),
                "2026-11-29",
                "2026-12-03"
            )
            .len(),
            3
        );
        let mut w = routine(Cadence::Weekly, "2026-12-01");
        w.weekdays = 0b0000101; // Monday and Wednesday
        assert_eq!(
            dates(&w, "2026-12-01", "2026-12-14"),
            ["2026-12-02", "2026-12-07", "2026-12-09", "2026-12-14"]
        );
        let mut m = routine(Cadence::Monthly, "2026-01-01");
        m.month_days = (1 << 14) | (1 << 30); // the 15th and the 31st
        assert_eq!(
            dates(&m, "2027-02-01", "2027-04-30"),
            [
                "2027-02-15",
                "2027-02-28",
                "2027-03-15",
                "2027-03-31",
                "2027-04-15",
                "2027-04-30"
            ]
        );
    }

    #[test]
    fn streak_rules() {
        let mut r = routine(Cadence::Daily, "2026-12-01");
        let t = DateTime::parse("2026-12-01", "09:00").unwrap();
        for s in ["2026-12-02", "2026-12-03", "2026-12-04"] {
            r.done.insert(day(s), t);
        }
        assert_eq!(streak(&r, day("2026-12-05")), 3);
        r.done.insert(day("2026-12-05"), t);
        assert_eq!(streak(&r, day("2026-12-05")), 4);
        assert_eq!(streak(&r, day("2026-12-07")), 0);
    }

    #[test]
    fn validation() {
        let mut r = routine(Cadence::Weekly, "2026-12-01");
        r.weekdays = 0;
        assert!(r.validate().is_err());
        r.cadence = Cadence::Monthly;
        r.month_days = 0;
        assert!(r.validate().is_err());
        r.month_days = 1;
        assert!(r.validate().is_ok());
    }
}
