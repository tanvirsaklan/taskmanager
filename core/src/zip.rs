//! A deliberately narrow ZIP reader and writer: exactly one uncompressed entry.
//!
//! Anything else is rejected. Nothing is ever extracted to a file path and
//! nothing is decompressed, which rules out path traversal and zip bombs.

use crate::crc32::crc32;

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const LOCAL_LEN: usize = 30;
const CENTRAL_LEN: usize = 46;
const END_LEN: usize = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZipError {
    /// Not an archive in the exact layout this app writes.
    Unsupported,
    /// The archive is truncated or its checksum does not match.
    Damaged,
    TooLarge,
}

/// Size of the archive around a payload.
pub const fn overhead(name_len: usize) -> usize {
    LOCAL_LEN + CENTRAL_LEN + END_LEN + 2 * name_len
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// `name` and `data` are controlled by the caller and are far below ZIP32 limits.
pub fn write_single(name: &str, data: &[u8]) -> Result<Vec<u8>, ZipError> {
    let size = u32::try_from(data.len()).map_err(|_| ZipError::TooLarge)?;
    let name_len = u16::try_from(name.len()).map_err(|_| ZipError::TooLarge)?;
    let crc = crc32(data);
    // 1980-01-01, the earliest DOS date; the real time lives inside the backup.
    const DOS_DATE: u16 = 0x0021;

    let mut out = Vec::with_capacity(data.len() + overhead(name.len()));
    put32(&mut out, LOCAL);
    for v in [20, 0, 0, 0, DOS_DATE] {
        put16(&mut out, v); // version, flags, method (stored), time, date
    }
    put32(&mut out, crc);
    put32(&mut out, size);
    put32(&mut out, size);
    put16(&mut out, name_len);
    put16(&mut out, 0);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(data);

    let central_at = u32::try_from(out.len()).map_err(|_| ZipError::TooLarge)?;
    put32(&mut out, CENTRAL);
    for v in [20, 20, 0, 0, 0, DOS_DATE] {
        put16(&mut out, v); // made by, needed, flags, method, time, date
    }
    put32(&mut out, crc);
    put32(&mut out, size);
    put32(&mut out, size);
    put16(&mut out, name_len);
    for _ in 0..4 {
        put16(&mut out, 0); // extra, comment, disk, internal attributes
    }
    put32(&mut out, 0); // external attributes
    put32(&mut out, 0); // local header offset
    out.extend_from_slice(name.as_bytes());
    let central_size = out.len() as u32 - central_at;

    put32(&mut out, END);
    for v in [0, 0, 1, 1] {
        put16(&mut out, v); // disk, central disk, entries here, entries total
    }
    put32(&mut out, central_size);
    put32(&mut out, central_at);
    put16(&mut out, 0);
    Ok(out)
}

fn get<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N], ZipError> {
    let end = at.checked_add(N).ok_or(ZipError::Damaged)?;
    let slice = b.get(at..end).ok_or(ZipError::Damaged)?;
    let mut out = [0; N];
    out.copy_from_slice(slice);
    Ok(out)
}
fn get16(b: &[u8], at: usize) -> Result<u16, ZipError> {
    Ok(u16::from_le_bytes(get(b, at)?))
}
fn get32(b: &[u8], at: usize) -> Result<u32, ZipError> {
    Ok(u32::from_le_bytes(get(b, at)?))
}

fn require(ok: bool, otherwise: ZipError) -> Result<(), ZipError> {
    if ok {
        Ok(())
    } else {
        Err(otherwise)
    }
}

/// Returns the single entry called `name`, at most `max` bytes long.
pub fn read_single<'a>(zip: &'a [u8], name: &str, max: usize) -> Result<&'a [u8], ZipError> {
    use ZipError::{Damaged, TooLarge, Unsupported};
    require(zip.len() <= max.saturating_add(overhead(name.len())), TooLarge)?;
    require(zip.len() >= 4 && get32(zip, 0)? == LOCAL, Unsupported)?;
    require(zip.len() >= overhead(name.len()), Damaged)?;

    let end = zip.len() - END_LEN;
    require(get32(zip, end)? == END, Damaged)?;
    require(get16(zip, end + 4)? == 0 && get16(zip, end + 6)? == 0, Unsupported)?;
    require(get16(zip, end + 8)? == 1 && get16(zip, end + 10)? == 1, Unsupported)?;
    require(get16(zip, end + 20)? == 0, Unsupported)?;
    let central_size = get32(zip, end + 12)? as usize;
    let central = get32(zip, end + 16)? as usize;
    require(central_size == CENTRAL_LEN + name.len(), Unsupported)?;
    require(central.checked_add(central_size) == Some(end), Damaged)?;

    require(get32(zip, central)? == CENTRAL, Damaged)?;
    require(get16(zip, central + 8)? == 0, Unsupported)?; // flags
    require(get16(zip, central + 10)? == 0, Unsupported)?; // stored only
    let crc = get32(zip, central + 16)?;
    let size = get32(zip, central + 20)? as usize;
    require(get32(zip, central + 24)? as usize == size, Damaged)?;
    require(usize::from(get16(zip, central + 28)?) == name.len(), Unsupported)?;
    require(get16(zip, central + 30)? == 0 && get16(zip, central + 32)? == 0, Unsupported)?;
    require(get32(zip, central + 42)? == 0, Damaged)?;
    require(&zip[central + CENTRAL_LEN..end] == name.as_bytes(), Unsupported)?;
    require(size <= max, TooLarge)?;

    require(get16(zip, 6)? == 0 && get16(zip, 8)? == 0, Damaged)?;
    require(get32(zip, 14)? == crc, Damaged)?;
    require(get32(zip, 18)? as usize == size && get32(zip, 22)? as usize == size, Damaged)?;
    require(usize::from(get16(zip, 26)?) == name.len() && get16(zip, 28)? == 0, Damaged)?;
    let start = LOCAL_LEN + name.len();
    require(zip.get(LOCAL_LEN..start) == Some(name.as_bytes()), Damaged)?;
    require(start.checked_add(size) == Some(central), Damaged)?;

    let data = &zip[start..central];
    require(crc32(data) == crc, Damaged)?;
    Ok(data)
}
