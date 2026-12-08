//! Hand-written binary format. Decoding checks everything and never panics.
use super::date::{Date, DateTime};
use super::model::*;
use std::collections::{BTreeMap, HashSet};

/// Schema 3 split tasks and routines; schema 4 added income and expenses.
/// Schemas 1 to 3 are still read (1 and 2 are converted).
const VERSION: u16 = 4;

#[derive(Debug, PartialEq, Eq)]
pub struct Corrupt;

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes())
    }
    fn date(&mut self, d: Date) {
        self.u32(d.to_days() as u32)
    }
    fn dt(&mut self, d: DateTime) {
        self.u32(d.to_minutes() as u32)
    }
    fn opt_dt(&mut self, d: Option<DateTime>) {
        match d {
            Some(d) => {
                self.u8(1);
                self.dt(d)
            }
            None => self.u8(0),
        }
    }
}

struct R<'a>(&'a [u8]);
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Corrupt> {
        if n > self.0.len() {
            return Err(Corrupt);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, Corrupt> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Corrupt> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| Corrupt)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, Corrupt> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| Corrupt)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, Corrupt> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| Corrupt)?,
        ))
    }
    fn flag(&mut self) -> Result<bool, Corrupt> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Corrupt),
        }
    }
    fn str(&mut self, max_chars: usize) -> Result<String, Corrupt> {
        let n = self.u32()? as usize;
        if n > max_chars * 4 {
            return Err(Corrupt);
        }
        let s = std::str::from_utf8(self.take(n)?).map_err(|_| Corrupt)?;
        if s.chars().count() > max_chars {
            return Err(Corrupt);
        }
        Ok(s.to_string())
    }
    fn date(&mut self) -> Result<Date, Corrupt> {
        Date::from_days(i64::from(self.u32()?)).ok_or(Corrupt)
    }
    fn dt(&mut self) -> Result<DateTime, Corrupt> {
        DateTime::from_minutes(i64::from(self.u32()?)).ok_or(Corrupt)
    }
    fn opt_dt(&mut self) -> Result<Option<DateTime>, Corrupt> {
        Ok(if self.flag()? { Some(self.dt()?) } else { None })
    }
    fn tag<T>(&mut self, f: fn(u8) -> Option<T>) -> Result<T, Corrupt> {
        f(self.u8()?).ok_or(Corrupt)
    }
}

pub fn encode(d: &AppData) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.0.extend_from_slice(&VERSION.to_le_bytes());
    let s = &d.settings;
    w.str(&s.name);
    w.u8(s.theme.tag());
    w.u8(s.week_start as u8);
    w.u8(s.notify.into());
    w.u8(s.onboarded.into());
    w.opt_dt(s.alerts_checked);
    w.u64(d.next_id);
    w.u32(d.tasks.len() as u32);
    for t in &d.tasks {
        w.u64(t.id);
        w.str(&t.title);
        w.str(&t.notes);
        w.str(&t.category);
        w.u8(t.priority.tag());
        w.dt(t.deadline);
        w.opt_dt(t.reminder);
        w.dt(t.created);
        w.u8(t.status.tag());
        w.opt_dt(t.completed);
    }
    w.u32(d.routines.len() as u32);
    for r in &d.routines {
        w.u64(r.id);
        w.str(&r.title);
        w.str(&r.notes);
        w.u8(r.cadence.tag());
        w.u8(r.weekdays);
        w.u32(r.month_days);
        w.u8(r.hour as u8);
        w.u8(r.minute as u8);
        w.u8(r.active.into());
        w.date(r.start);
        w.dt(r.created);
        w.u32(r.done.len() as u32);
        for (date, at) in &r.done {
            w.date(*date);
            w.dt(*at);
        }
    }
    for cats in [&d.income_cats, &d.expense_cats] {
        w.u32(cats.len() as u32);
        for c in cats.iter() {
            w.u64(c.id);
            w.str(&c.name);
            w.u64(c.limit as u64);
        }
    }
    for entries in [&d.incomes, &d.expenses] {
        w.u32(entries.len() as u32);
        for e in entries.iter() {
            w.u64(e.id);
            w.date(e.date);
            w.str(&e.title);
            w.u64(e.category);
            w.u64(e.amount as u64);
            w.str(&e.note);
        }
    }
    w.0
}

fn settings(r: &mut R) -> Result<(Settings, u64), Corrupt> {
    let name = r.str(MAX_NAME)?;
    let theme = r.tag(ThemePref::from_tag)?;
    let week_start = u32::from(r.u8()?);
    if week_start > 6 {
        return Err(Corrupt);
    }
    let s = Settings {
        name,
        theme,
        week_start,
        notify: r.flag()?,
        onboarded: r.flag()?,
        alerts_checked: r.opt_dt()?,
    };
    Ok((s, r.u64()?))
}

fn new_id(ids: &mut HashSet<u64>, id: u64, next_id: u64) -> Result<u64, Corrupt> {
    if id == 0 || id >= next_id || !ids.insert(id) {
        return Err(Corrupt);
    }
    Ok(id)
}

pub fn decode(bytes: &[u8]) -> Result<AppData, Corrupt> {
    let mut r = R(bytes);
    let version = r.u16()?;
    if !(1..=VERSION).contains(&version) {
        return Err(Corrupt);
    }
    let (settings, next_id) = settings(&mut r)?;
    let mut data = AppData {
        settings,
        next_id,
        ..AppData::default()
    };
    let mut ids = HashSet::new();
    if version < 3 {
        legacy(&mut r, version, &mut data, &mut ids)?;
    } else {
        let count = r.u32()? as usize;
        if count > MAX_TASKS {
            return Err(Corrupt);
        }
        for _ in 0..count {
            let id = new_id(&mut ids, r.u64()?, next_id)?;
            let t = Task {
                id,
                title: r.str(MAX_TITLE)?,
                notes: r.str(MAX_NOTES)?,
                category: r.str(MAX_CATEGORY)?,
                priority: r.tag(Priority::from_tag)?,
                deadline: r.dt()?,
                reminder: r.opt_dt()?,
                created: r.dt()?,
                status: r.tag(Status::from_tag)?,
                completed: r.opt_dt()?,
            };
            t.validate().map_err(|_| Corrupt)?;
            data.tasks.push(t);
        }
        let count = r.u32()? as usize;
        if count > MAX_ROUTINES {
            return Err(Corrupt);
        }
        for _ in 0..count {
            let id = new_id(&mut ids, r.u64()?, next_id)?;
            let (title, notes) = (r.str(MAX_TITLE)?, r.str(MAX_NOTES)?);
            let mut x = Routine {
                id,
                title,
                notes,
                cadence: r.tag(Cadence::from_tag)?,
                weekdays: r.u8()?,
                month_days: r.u32()?,
                hour: u32::from(r.u8()?),
                minute: u32::from(r.u8()?),
                active: r.flag()?,
                start: r.date()?,
                created: r.dt()?,
                done: BTreeMap::new(),
            };
            let n = r.u32()? as usize;
            if n > MAX_RECORDS {
                return Err(Corrupt);
            }
            for _ in 0..n {
                let (date, at) = (r.date()?, r.dt()?);
                if x.done.insert(date, at).is_some() {
                    return Err(Corrupt);
                }
            }
            x.validate().map_err(|_| Corrupt)?;
            data.routines.push(x);
        }
        if version >= 4 {
            finance(&mut r, &mut data, &mut ids)?;
        }
    }
    if !r.0.is_empty() {
        return Err(Corrupt);
    }
    Ok(data)
}

fn finance(r: &mut R, data: &mut AppData, ids: &mut HashSet<u64>) -> Result<(), Corrupt> {
    let next_id = data.next_id;
    for expense in [false, true] {
        let count = r.u32()? as usize;
        if count > MAX_CATEGORIES {
            return Err(Corrupt);
        }
        for _ in 0..count {
            let c = Category {
                id: new_id(ids, r.u64()?, next_id)?,
                name: r.str(MAX_CATEGORY)?,
                limit: i64::try_from(r.u64()?).map_err(|_| Corrupt)?,
            };
            if c.name.trim().is_empty()
                || !(0..=MAX_MONEY).contains(&c.limit)
                || (!expense && c.limit != 0)
            {
                return Err(Corrupt);
            }
            if expense {
                data.expense_cats.push(c)
            } else {
                data.income_cats.push(c)
            }
        }
    }
    for expense in [false, true] {
        let count = r.u32()? as usize;
        if count > MAX_ENTRIES {
            return Err(Corrupt);
        }
        for _ in 0..count {
            let e = Entry {
                id: new_id(ids, r.u64()?, next_id)?,
                date: r.date()?,
                title: r.str(MAX_TITLE)?,
                category: r.u64()?,
                amount: i64::try_from(r.u64()?).map_err(|_| Corrupt)?,
                note: r.str(MAX_NOTES)?,
            };
            let known = data.cats(expense).iter().any(|c| c.id == e.category);
            if e.title.trim().is_empty() || !(1..=MAX_MONEY).contains(&e.amount) || !known {
                return Err(Corrupt);
            }
            if expense {
                data.expenses.push(e)
            } else {
                data.incomes.push(e)
            }
        }
    }
    Ok(())
}

/// Schemas 1 and 2 had one kind of item with a repeat setting. Once and yearly items become tasks;
/// daily, weekly and monthly items become routines that keep the days already checked.
fn legacy(
    r: &mut R,
    version: u16,
    data: &mut AppData,
    ids: &mut HashSet<u64>,
) -> Result<(), Corrupt> {
    let count = r.u32()? as usize;
    if count > MAX_TASKS {
        return Err(Corrupt);
    }
    for _ in 0..count {
        let id = new_id(ids, r.u64()?, data.next_id)?;
        let (title, notes, category) = (r.str(MAX_TITLE)?, r.str(MAX_NOTES)?, r.str(MAX_CATEGORY)?);
        let priority = r.tag(Priority::from_tag)?;
        let repeat = r.u8()?; // 0 once, 1 daily, 2 monthly, 3 yearly, 4 weekly (schema 2)
        if repeat > if version >= 2 { 4 } else { 3 } {
            return Err(Corrupt);
        }
        if version >= 2 {
            r.flag()?; // the routine mark of schema 2
        }
        let deadline = r.dt()?;
        let lead = if r.flag()? { Some(r.u32()?) } else { None };
        let created = r.dt()?;
        let n = r.u32()? as usize;
        if n > MAX_RECORDS {
            return Err(Corrupt);
        }
        let mut records = BTreeMap::new();
        for _ in 0..n {
            let date = r.date()?;
            let rec = (r.tag(Status::from_tag)?, r.opt_dt()?);
            if records.insert(date, rec).is_some() {
                return Err(Corrupt);
            }
        }
        if matches!(repeat, 1 | 2 | 4) {
            let first = deadline.date;
            let routine = Routine {
                id,
                title,
                notes,
                cadence: match repeat {
                    1 => Cadence::Daily,
                    4 => Cadence::Weekly,
                    _ => Cadence::Monthly,
                },
                weekdays: 1 << first.weekday(),
                month_days: 1 << (first.day - 1),
                hour: deadline.hour,
                minute: deadline.minute,
                active: true,
                start: first,
                created,
                done: records
                    .iter()
                    .filter(|(_, (s, _))| *s == Status::Done)
                    .map(|(d, (_, at))| {
                        (
                            *d,
                            at.unwrap_or(DateTime {
                                date: *d,
                                ..deadline
                            }),
                        )
                    })
                    .collect(),
            };
            routine.validate().map_err(|_| Corrupt)?;
            data.routines.push(routine);
        } else {
            let (status, completed) = records
                .get(&deadline.date)
                .copied()
                .unwrap_or((Status::NotDone, None));
            let task = Task {
                id,
                title,
                notes,
                category,
                priority,
                deadline,
                reminder: lead.and_then(|m| deadline.add_minutes(-i64::from(m))),
                created,
                status,
                completed,
            };
            task.validate().map_err(|_| Corrupt)?;
            data.tasks.push(task);
        }
    }
    if data.routines.len() > MAX_ROUTINES {
        return Err(Corrupt);
    }
    Ok(())
}
