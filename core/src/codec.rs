//! Binary serialisation with strict limits. Every length, count, tag and date is
//! validated, and trailing bytes are rejected.

use std::collections::BTreeMap;
use std::fmt;

use crate::date::{Date, DateTime};
use crate::model::*;

pub const SCHEMA: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    Truncated,
    TrailingBytes,
    UnsupportedSchema(u16),
    Invalid(&'static str),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::Truncated => f.write_str("data ends unexpectedly"),
            CodecError::TrailingBytes => f.write_str("unexpected data after the end"),
            CodecError::UnsupportedSchema(v) => {
                write!(f, "data version {v} needs a newer app version")
            }
            CodecError::Invalid(what) => write!(f, "invalid {what}"),
        }
    }
}

impl std::error::Error for CodecError {}

struct Writer<'a>(&'a mut Vec<u8>);

impl Writer<'_> {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn text(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn date(&mut self, d: Date) {
        self.u16(d.year() as u16);
        self.u8(d.month());
        self.u8(d.day());
    }
    fn datetime(&mut self, d: DateTime) {
        self.date(d.date);
        self.u8(d.hour());
        self.u8(d.minute());
    }
}

struct Reader<'a>(&'a [u8]);

type Parsed<T> = Result<T, CodecError>;

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Parsed<&'a [u8]> {
        if n > self.0.len() {
            return Err(CodecError::Truncated);
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }
    fn array<const N: usize>(&mut self) -> Parsed<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
    fn u8(&mut self) -> Parsed<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> Parsed<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Parsed<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Parsed<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn flag(&mut self) -> Parsed<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(CodecError::Invalid("flag")),
        }
    }
    fn text(&mut self, max_chars: usize) -> Parsed<String> {
        let len = self.u32()? as usize;
        if len > max_chars.saturating_mul(4) {
            return Err(CodecError::Invalid("text length"));
        }
        let s = std::str::from_utf8(self.take(len)?).map_err(|_| CodecError::Invalid("text"))?;
        if s.chars().count() > max_chars {
            return Err(CodecError::Invalid("text length"));
        }
        Ok(s.to_owned())
    }
    fn date(&mut self) -> Parsed<Date> {
        let (y, m, d) = (self.u16()?, self.u8()?, self.u8()?);
        Date::new(i32::from(y), m, d).ok_or(CodecError::Invalid("date"))
    }
    fn datetime(&mut self) -> Parsed<DateTime> {
        let date = self.date()?;
        let (h, m) = (self.u8()?, self.u8()?);
        DateTime::new(date, h, m).ok_or(CodecError::Invalid("time"))
    }
    /// A list length. Never used to pre-allocate memory.
    fn count(&mut self, max: usize) -> Parsed<usize> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(CodecError::Invalid("count"));
        }
        Ok(n)
    }
}

/// Serialises everything, stamped with `saved_at`.
pub fn encode(data: &AppData, saved_at: DateTime) -> Vec<u8> {
    // Reserve generously up front so secrets are not left behind by reallocation.
    let estimate: usize = 256
        + data
            .tasks
            .iter()
            .map(|t| 96 + t.title.len() + t.notes.len() + t.category.len() + t.records.len() * 18)
            .sum::<usize>();
    let mut out = Vec::with_capacity(estimate);
    let mut w = Writer(&mut out);
    w.u16(SCHEMA);
    w.datetime(saved_at);
    let s = &data.settings;
    w.text(&s.name);
    w.u8(s.theme.tag());
    w.u8(s.week_start);
    w.u8(u8::from(s.notifications));
    w.u8(u8::from(s.deadline_alerts));
    w.u8(u8::from(data.onboarded));
    w.u64(data.next_id);
    w.u32(data.tasks.len() as u32);
    for t in &data.tasks {
        w.u64(t.id);
        w.text(&t.title);
        w.text(&t.notes);
        w.text(&t.category);
        w.u8(t.priority.tag());
        w.u8(t.repeat.tag());
        w.datetime(t.deadline);
        match t.remind_before {
            Some(m) => {
                w.u8(1);
                w.u32(m);
            }
            None => w.u8(0),
        }
        w.date(t.generated_from);
        w.datetime(t.created);
        w.u32(t.records.len() as u32);
        for r in t.records.values() {
            w.datetime(r.due);
            w.u8(r.status.tag());
            match r.completed {
                Some(c) => {
                    w.u8(1);
                    w.datetime(c);
                }
                None => w.u8(0),
            }
        }
    }
    out
}

/// Parses and validates the output of [`encode`].
pub fn decode(bytes: &[u8]) -> Result<(AppData, DateTime), CodecError> {
    let mut r = Reader(bytes);
    let schema = r.u16()?;
    if schema != SCHEMA {
        return Err(CodecError::UnsupportedSchema(schema));
    }
    let saved_at = r.datetime()?;
    let name = r.text(MAX_NAME)?;
    let theme = ThemePref::from_tag(r.u8()?).ok_or(CodecError::Invalid("theme"))?;
    let week_start = r.u8()?;
    if week_start > 6 {
        return Err(CodecError::Invalid("week start"));
    }
    let notifications = r.flag()?;
    let deadline_alerts = r.flag()?;
    let onboarded = r.flag()?;
    let next_id = r.u64()?;
    let task_count = r.count(MAX_TASKS)?;
    let mut tasks = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..task_count {
        let id = r.u64()?;
        if id == 0 || id >= next_id || !ids.insert(id) {
            return Err(CodecError::Invalid("task id"));
        }
        let title = r.text(MAX_TITLE)?;
        if title.trim().is_empty() {
            return Err(CodecError::Invalid("title"));
        }
        let notes = r.text(MAX_NOTES)?;
        let category = r.text(MAX_CATEGORY)?;
        let priority = Priority::from_tag(r.u8()?).ok_or(CodecError::Invalid("priority"))?;
        let repeat = Repeat::from_tag(r.u8()?).ok_or(CodecError::Invalid("repeat"))?;
        let deadline = r.datetime()?;
        let remind_before = if r.flag()? {
            let m = r.u32()?;
            if m > MAX_REMIND_MINUTES {
                return Err(CodecError::Invalid("reminder"));
            }
            Some(m)
        } else {
            None
        };
        let generated_from = r.date()?;
        let created = r.datetime()?;
        let record_count = r.count(MAX_RECORDS)?;
        let mut records = BTreeMap::new();
        for _ in 0..record_count {
            let due = r.datetime()?;
            let status = Status::from_tag(r.u8()?).ok_or(CodecError::Invalid("status"))?;
            let completed = if r.flag()? { Some(r.datetime()?) } else { None };
            if completed.is_some() != (status == Status::Done) {
                return Err(CodecError::Invalid("completion"));
            }
            if records.insert(due.date, Record { due, status, completed }).is_some() {
                return Err(CodecError::Invalid("duplicate record"));
            }
        }
        tasks.push(Task {
            id,
            title,
            notes,
            category,
            priority,
            repeat,
            deadline,
            remind_before,
            generated_from,
            created,
            records,
        });
    }
    if !r.0.is_empty() {
        return Err(CodecError::TrailingBytes);
    }
    let settings = Settings { name, theme, week_start, notifications, deadline_alerts };
    Ok((AppData { settings, tasks, next_id, onboarded }, saved_at))
}
