//! A ZIP holding exactly one stored entry. Anything else is rejected.
use crate::domain::crc32::crc32;

#[derive(Debug, PartialEq, Eq)]
pub struct BadZip;

fn p16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes())
}
fn p32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes())
}

pub fn write(name: &str, data: &[u8]) -> Vec<u8> {
    let (crc, len, n) = (crc32(data), data.len() as u32, name.len() as u16);
    // Fields shared by both headers: version, flags, method, time, date (1980-01-01), crc, sizes, name length, extra length.
    let mut common = Vec::new();
    for x in [20, 0, 0, 0, 0x21] {
        p16(&mut common, x)
    }
    p32(&mut common, crc);
    p32(&mut common, len);
    p32(&mut common, len);
    p16(&mut common, n);
    p16(&mut common, 0);
    let mut z = Vec::new();
    p32(&mut z, 0x0403_4b50);
    z.extend_from_slice(&common);
    z.extend_from_slice(name.as_bytes());
    z.extend_from_slice(data);
    let cd = z.len() as u32;
    p32(&mut z, 0x0201_4b50);
    p16(&mut z, 20);
    z.extend_from_slice(&common);
    for x in [0, 0, 0] {
        p16(&mut z, x)
    } // comment, disk, internal attributes
    p32(&mut z, 0);
    p32(&mut z, 0);
    z.extend_from_slice(name.as_bytes());
    let size = z.len() as u32 - cd;
    p32(&mut z, 0x0605_4b50);
    for x in [0, 0, 1, 1] {
        p16(&mut z, x)
    }
    p32(&mut z, size);
    p32(&mut z, cd);
    p16(&mut z, 0);
    z
}

/// The file must be byte-for-byte what `write` produces for its content, so every other layout fails.
pub fn read(zip: &[u8], name: &str, max: usize) -> Result<Vec<u8>, BadZip> {
    if zip.len() < 30 || zip.len() > max + 200 + 2 * name.len() {
        return Err(BadZip);
    }
    let size = u32::from_le_bytes(zip[18..22].try_into().map_err(|_| BadZip)?) as usize;
    let start = 30 + name.len();
    if size > max {
        return Err(BadZip);
    }
    let data = zip.get(start..start + size).ok_or(BadZip)?;
    if write(name, data) != zip {
        return Err(BadZip);
    }
    Ok(data.to_vec())
}
