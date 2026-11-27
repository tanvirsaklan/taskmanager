//! Minimal civil (wall-clock) dates. Tasks are stored as local wall-clock time,
//! so "09:00" stays 09:00 when the user changes time zone or DST starts.

use std::fmt;

pub const MIN_YEAR: i32 = 1970;
pub const MAX_YEAR: i32 = 2200;

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Field order makes the derived ordering chronological.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 31,
    }
}

impl Date {
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        let valid = (MIN_YEAR..=MAX_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        valid.then_some(Date { year, month, day })
    }

    pub const MIN: Date = Date { year: MIN_YEAR, month: 1, day: 1 };
    pub const MAX: Date = Date { year: MAX_YEAR, month: 12, day: 31 };

    pub fn year(self) -> i32 {
        self.year
    }
    pub fn month(self) -> u8 {
        self.month
    }
    pub fn day(self) -> u8 {
        self.day
    }

    /// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let mp = if m > 2 { m - 3 } else { m + 9 };
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Inverse of [`Date::to_days`], clamped to the supported range.
    pub fn from_days(days: i64) -> Date {
        let days = days.clamp(Date::MIN.to_days(), Date::MAX.to_days());
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Date { year, month, day }
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days().saturating_add(n))
    }

    /// Adds calendar months, clamping the day (31 Jan + 1 month = 28/29 Feb).
    /// Returns `None` outside the supported years.
    pub fn add_months(self, n: i64) -> Option<Date> {
        let total = i64::from(self.year) * 12 + i64::from(self.month) - 1 + n;
        let year = i32::try_from(total.div_euclid(12)).ok()?;
        let month = (total.rem_euclid(12) + 1) as u8;
        if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
            return None;
        }
        Date::new(year, month, self.day.min(days_in_month(year, month)))
    }

    /// 0 = Monday ... 6 = Sunday.
    pub fn weekday(self) -> u8 {
        (self.to_days() + 3).rem_euclid(7) as u8
    }

    /// First day of the week containing `self`; `first` is 0 = Monday ... 6 = Sunday.
    pub fn week_start(self, first: u8) -> Date {
        let back = (i64::from(self.weekday()) - i64::from(first % 7)).rem_euclid(7);
        self.add_days(-back)
    }

    pub fn parse(s: &str) -> Option<Date> {
        let mut it = s.split('-');
        let year = it.next()?.parse().ok()?;
        let month = it.next()?.parse().ok()?;
        let day = it.next()?.parse().ok()?;
        if it.next().is_some() {
            return None;
        }
        Date::new(year, month, day)
    }

    pub fn month_name(self) -> &'static str {
        MONTHS[usize::from(self.month - 1)]
    }

    pub fn weekday_name(self) -> &'static str {
        WEEKDAYS[usize::from(self.weekday())]
    }

    /// "Thu 26 Nov"
    pub fn short(self) -> String {
        format!("{} {} {}", self.weekday_name(), self.day, self.month_name())
    }
}

/// ISO format, as used by `<input type="date">`.
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub date: Date,
    hour: u8,
    minute: u8,
}

impl DateTime {
    pub fn new(date: Date, hour: u8, minute: u8) -> Option<DateTime> {
        (hour < 24 && minute < 60).then_some(DateTime { date, hour, minute })
    }

    pub fn hour(self) -> u8 {
        self.hour
    }
    pub fn minute(self) -> u8 {
        self.minute
    }

    /// Wall-clock minutes since 1970-01-01 00:00 (no time zone involved).
    pub fn to_minutes(self) -> i64 {
        self.date.to_days() * 1440 + i64::from(self.hour) * 60 + i64::from(self.minute)
    }

    pub fn from_minutes(minutes: i64) -> DateTime {
        let minutes = minutes.clamp(Date::MIN.to_days() * 1440, Date::MAX.to_days() * 1440 + 1439);
        let of_day = minutes.rem_euclid(1440);
        DateTime {
            date: Date::from_days(minutes.div_euclid(1440)),
            hour: (of_day / 60) as u8,
            minute: (of_day % 60) as u8,
        }
    }

    pub fn add_minutes(self, n: i64) -> DateTime {
        DateTime::from_minutes(self.to_minutes().saturating_add(n))
    }

    /// Same time of day on another date.
    pub fn on(self, date: Date) -> DateTime {
        DateTime { date, ..self }
    }

    /// Parses the values of a date input and a time input ("HH:MM" or "HH:MM:SS").
    pub fn parse(date: &str, time: &str) -> Option<DateTime> {
        let date = Date::parse(date)?;
        let mut it = time.split(':');
        let hour = it.next()?.parse().ok()?;
        let minute = it.next()?.parse().ok()?;
        DateTime::new(date, hour, minute)
    }

    pub fn time_string(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}
