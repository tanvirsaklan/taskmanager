//! Crash-safe local storage in the app's private directory.
//!
//! `tasks.db` is replaced atomically and the previous version is kept as
//! `tasks.bak`. A checksum detects damage; damaged files are set aside, never
//! overwritten. The local file is not encrypted: the OS sandbox protects it.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::codec;
use crate::crc32::crc32;
use crate::date::DateTime;
use crate::model::AppData;

const MAGIC: &[u8; 8] = b"TMDATA1\0";
const MAIN: &str = "tasks.db";
const TEMP: &str = "tasks.tmp";
const BACKUP: &str = "tasks.bak";
const BACKUP_TEMP: &str = "tasks.bak.tmp";
const MAX_SIZE: u64 = 64 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// Nothing has been saved yet.
    Fresh,
    Ok(AppData),
    /// The main file was unusable; an older or interrupted save was used.
    Recovered(AppData),
    /// Files exist but none is readable. They were renamed to `*.damaged`.
    Damaged,
}

fn frame(data: &AppData, now: DateTime) -> Vec<u8> {
    let body = codec::encode(data, now);
    let mut out = Vec::with_capacity(body.len() + 16);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(&body).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn unframe(bytes: &[u8]) -> Option<AppData> {
    if bytes.len() < 16 || &bytes[..8] != MAGIC {
        return None;
    }
    let len = u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize;
    let crc = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
    let body = &bytes[16..];
    if body.len() != len || crc32(body) != crc {
        return None;
    }
    codec::decode(body).ok().map(|(data, _)| data)
}

/// `Ok(None)` when absent, `Ok(Some(None))` when present but invalid. Real I/O
/// failures are errors, so a temporarily unreadable file is never discarded.
fn read(path: &Path) -> io::Result<Option<Option<AppData>>> {
    match fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(m) if m.len() > MAX_SIZE => Ok(Some(None)),
        Ok(_) => Ok(Some(unframe(&fs::read(path)?))),
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

fn sync_dir(dir: &Path) {
    // Best effort: not every platform allows syncing a directory.
    if let Ok(f) = fs::File::open(dir) {
        let _ = f.sync_all();
    }
}

pub fn save(dir: &Path, data: &AppData, now: DateTime) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = frame(data, now);
    if unframe(&bytes).as_ref() != Some(data) {
        // Never persist something that could not be loaded again.
        return Err(io::Error::new(io::ErrorKind::InvalidData, "data failed validation"));
    }
    let (main, temp) = (dir.join(MAIN), dir.join(TEMP));
    write_synced(&temp, &bytes)?;
    if let Ok(Some(Some(_))) = read(&main) {
        let staged = dir.join(BACKUP_TEMP);
        fs::copy(&main, &staged)?;
        fs::File::open(&staged)?.sync_all()?;
        fs::rename(&staged, dir.join(BACKUP))?;
    }
    fs::rename(&temp, &main)?;
    sync_dir(dir);
    Ok(())
}

fn set_aside(path: &Path) -> io::Result<()> {
    for n in 1..1000 {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{n}.damaged"));
        let target = PathBuf::from(name);
        if !target.exists() {
            return fs::rename(path, target);
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "too many damaged files"))
}

pub fn load(dir: &Path) -> io::Result<Loaded> {
    let main = read(&dir.join(MAIN))?;
    if let Some(Some(data)) = main {
        return Ok(Loaded::Ok(data));
    }
    // A complete temp file is newer than the backup.
    let temp = read(&dir.join(TEMP))?;
    let backup = read(&dir.join(BACKUP))?;
    let any_file = main.is_some() || temp.is_some() || backup.is_some();
    // Keep a damaged main file for inspection before anything replaces it.
    if main.is_some() {
        set_aside(&dir.join(MAIN))?;
    }
    if let Some(data) = temp.clone().flatten().or_else(|| backup.clone().flatten()) {
        return Ok(Loaded::Recovered(data));
    }
    if !any_file {
        return Ok(Loaded::Fresh);
    }
    for name in [TEMP, BACKUP] {
        let path = dir.join(name);
        if path.exists() {
            set_aside(&path)?;
        }
    }
    // An interrupted very first save leaves only a partial temp file.
    if main.is_none() && backup.is_none() {
        return Ok(Loaded::Fresh);
    }
    Ok(Loaded::Damaged)
}
