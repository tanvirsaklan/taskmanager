//! Local wall-clock dates, years 1970 to 2200. No time zones.
use std::fmt;

pub const MIN_YEAR: i32 = 1970;
pub const MAX_YEAR: i32 = 2200;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        let ok = (MIN_YEAR..=MAX_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        ok.then_some(Date { year, month, day })
    }
    /// Days since 1970-01-01.
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = i64::from((self.month + 9) % 12);
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
    pub fn from_days(days: i64) -> Option<Date> {
        if !(0..=100_000).contains(&days) {
            return None;
        }
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Date::new(year, month, day)
    }
    pub fn add_days(self, n: i64) -> Option<Date> {
        Date::from_days(self.to_days().checked_add(n)?)
    }
    /// Keeps the day, clamped to the end of shorter months.
    pub fn add_months(self, n: i64) -> Option<Date> {
        let total = (i64::from(self.year) * 12 + i64::from(self.month) - 1).checked_add(n)?;
        let year = i32::try_from(total.div_euclid(12)).ok()?;
        let month = total.rem_euclid(12) as u32 + 1;
        Date::new(year, month, self.day.min(days_in_month(year, month)))
    }
    /// 0 = Monday.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32
    }
    pub fn week_start(self, first: u32) -> Date {
        let back = (self.weekday() + 7 - first % 7) % 7;
        self.add_days(-i64::from(back)).unwrap_or(self)
    }
    pub fn parse(s: &str) -> Option<Date> {
        let mut p = s.split('-');
        let (y, m, d) = (p.next()?, p.next()?, p.next()?);
        if p.next().is_some() {
            return None;
        }
        Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    }
    pub fn month_name(self) -> &'static str {
        MONTHS[(self.month - 1) as usize]
    }
    pub fn weekday_name(self) -> &'static str {
        WEEKDAYS[self.weekday() as usize]
    }
    pub fn short(self) -> String {
        format!(
            "{} {} {}",
            &self.weekday_name()[..3],
            self.day,
            &self.month_name()[..3]
        )
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub date: Date,
    pub hour: u32,
    pub minute: u32,
}

impl DateTime {
    pub fn new(date: Date, hour: u32, minute: u32) -> Option<DateTime> {
        (hour < 24 && minute < 60).then_some(DateTime { date, hour, minute })
    }
    pub fn parse(date: &str, time: &str) -> Option<DateTime> {
        let (h, m) = time.split_once(':')?;
        DateTime::new(Date::parse(date)?, h.parse().ok()?, m.parse().ok()?)
    }
    pub fn time_string(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
    pub fn to_minutes(self) -> i64 {
        self.date.to_days() * 1440 + i64::from(self.hour * 60 + self.minute)
    }
    pub fn from_minutes(m: i64) -> Option<DateTime> {
        let date = Date::from_days(m.div_euclid(1440))?;
        let r = m.rem_euclid(1440) as u32;
        DateTime::new(date, r / 60, r % 60)
    }
    pub fn add_minutes(self, n: i64) -> Option<DateTime> {
        DateTime::from_minutes(self.to_minutes().checked_add(n)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_all_days() {
        let end = Date::new(MAX_YEAR, 12, 31).unwrap().to_days();
        let mut prev: Option<Date> = None;
        for n in 0..=end {
            let d = Date::from_days(n).unwrap();
            assert_eq!(d.to_days(), n);
            assert!(prev.is_none_or(|p| p < d));
            prev = Some(d);
        }
        assert!(Date::from_days(end + 1).is_none());
        assert_eq!(Date::new(1970, 1, 1).unwrap().weekday(), 3);
    }
    #[test]
    fn months_and_bad_input() {
        let jan = Date::new(2027, 1, 31).unwrap();
        assert_eq!(jan.add_months(1), Date::new(2027, 2, 28));
        assert_eq!(
            Date::new(2028, 1, 31).unwrap().add_months(1),
            Date::new(2028, 2, 29)
        );
        let lengths: Vec<u32> = (1..=12).map(|m| days_in_month(2027, m)).collect();
        assert_eq!(lengths, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        for bad in [
            "",
            "2026-13-01",
            "2026-02-30",
            "x-y-z",
            "2026-01-01-1",
            "1969-12-31",
        ] {
            assert!(Date::parse(bad).is_none());
        }
        assert!(DateTime::parse("2026-01-01", "24:00").is_none());
    }
}
