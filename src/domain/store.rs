//! Crash-safe local file. Not encrypted: it relies on the phone's app sandbox.
use super::codec;
use super::crc32::crc32;
use super::model::AppData;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"TMSTORE1";
const MAX_BODY: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Load {
    Fresh,
    Ok(AppData),
    Recovered(AppData),
    Damaged,
}

pub fn frame(body: &[u8]) -> Vec<u8> {
    let mut v = MAGIC.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(&crc32(body).to_le_bytes());
    v.extend_from_slice(body);
    v
}

pub fn unframe(f: &[u8]) -> Option<&[u8]> {
    if f.len() < 16 || &f[..8] != MAGIC {
        return None;
    }
    let len = u32::from_le_bytes(f[8..12].try_into().ok()?) as usize;
    let sum = u32::from_le_bytes(f[12..16].try_into().ok()?);
    let body = &f[16..];
    (len <= MAX_BODY && body.len() == len && crc32(body) == sum).then_some(body)
}

fn read(p: &Path) -> Option<AppData> {
    let mut v = Vec::new();
    fs::File::open(p)
        .ok()?
        .take(MAX_BODY as u64 + 17)
        .read_to_end(&mut v)
        .ok()?;
    codec::decode(unframe(&v)?).ok()
}

pub fn save(dir: &Path, data: &AppData) -> io::Result<()> {
    let body = codec::encode(data);
    if body.len() > MAX_BODY {
        return Err(io::Error::other("data is too large"));
    }
    fs::create_dir_all(dir)?;
    let (db, tmp, bak) = (
        dir.join("tasks.db"),
        dir.join("tasks.tmp"),
        dir.join("tasks.bak"),
    );
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&frame(&body))?;
    f.sync_all()?;
    // Only a readable file may replace the backup copy.
    if read(&db).is_some() {
        fs::rename(&db, &bak)?;
    }
    fs::rename(&tmp, &db)?;
    if let Ok(d) = fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

pub fn load(dir: &Path) -> Load {
    let names = ["tasks.db", "tasks.tmp", "tasks.bak"];
    let exists: Vec<bool> = names.iter().map(|n| dir.join(n).exists()).collect();
    if !exists.contains(&true) {
        let damaged = fs::read_dir(dir)
            .map(|r| {
                r.flatten()
                    .any(|e| e.file_name().to_string_lossy().ends_with(".damaged"))
            })
            .unwrap_or(false);
        return if damaged { Load::Damaged } else { Load::Fresh };
    }
    if let Some(d) = read(&dir.join("tasks.db")) {
        return Load::Ok(d);
    }
    let found = read(&dir.join("tasks.tmp")).or_else(|| read(&dir.join("tasks.bak")));
    // Keep every unreadable file for later inspection.
    for (i, n) in names.iter().enumerate() {
        let p = dir.join(n);
        if exists[i] && read(&p).is_none() {
            let mut k = 0;
            while dir.join(format!("{n}.{k}.damaged")).exists() {
                k += 1;
            }
            let _ = fs::rename(&p, dir.join(format!("{n}.{k}.damaged")));
        }
    }
    match found {
        Some(d) => Load::Recovered(d),
        None => Load::Damaged,
    }
}
