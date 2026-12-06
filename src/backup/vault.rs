//! Encrypted backup container inside a zip. The 72-byte header is authenticated.
use super::{cipher, zip};
use crate::domain::{codec, date::DateTime, model::AppData};

pub const ENTRY: &str = "tasks.vault";
const MAGIC: &[u8; 8] = b"TMVAULT\0";
const HEADER: usize = 72;
const TAG: usize = 16;
pub const MAX_PLAIN: usize = 16 * 1024 * 1024;
pub const MAX_FILE: usize = MAX_PLAIN + HEADER + TAG + 256;
pub const MIN_PASS: usize = 10;
pub const MAX_PASS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub memory_kib: u32,
    pub iterations: u32,
    pub lanes: u32,
}
impl Cost {
    pub const DEFAULT: Cost = Cost {
        memory_kib: 64 * 1024,
        iterations: 3,
        lanes: 1,
    };
    pub const MINIMUM: Cost = Cost {
        memory_kib: 19 * 1024,
        iterations: 2,
        lanes: 1,
    };
    pub fn allowed(self) -> bool {
        (19 * 1024..=256 * 1024).contains(&self.memory_kib)
            && (2..=10).contains(&self.iterations)
            && (1..=4).contains(&self.lanes)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum VaultError {
    Passphrase,
    Unreadable,
    TooLarge,
    Internal,
}

impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            VaultError::Passphrase => "Use at least 10 characters (and no more than 1024 bytes).",
            VaultError::Unreadable => "Wrong passphrase or damaged file.",
            VaultError::TooLarge => "There is too much data for one backup.",
            VaultError::Internal => "The backup could not be created.",
        })
    }
}

#[derive(Debug)]
pub struct Opened {
    pub data: AppData,
    pub created: DateTime,
}

pub fn check_passphrase(p: &str) -> Result<(), VaultError> {
    if p.chars().count() < MIN_PASS || p.len() > MAX_PASS {
        Err(VaultError::Passphrase)
    } else {
        Ok(())
    }
}

pub fn create(
    data: &AppData,
    pass: &str,
    created: DateTime,
    cost: Cost,
) -> Result<Vec<u8>, VaultError> {
    check_passphrase(pass)?;
    if !cost.allowed() {
        return Err(VaultError::Internal);
    }
    let mut plain = (created.to_minutes() as u32).to_le_bytes().to_vec();
    plain.extend_from_slice(&codec::encode(data));
    if plain.len() > MAX_PLAIN {
        return Err(VaultError::TooLarge);
    }
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    if !cipher::random(&mut salt) || !cipher::random(&mut nonce) {
        return Err(VaultError::Internal);
    }
    let mut v = MAGIC.to_vec();
    v.extend_from_slice(&1u16.to_le_bytes());
    v.push(1);
    v.push(1);
    for x in [cost.memory_kib, cost.iterations, cost.lanes] {
        v.extend_from_slice(&x.to_le_bytes())
    }
    v.extend_from_slice(&salt);
    v.extend_from_slice(&nonce);
    v.extend_from_slice(&(plain.len() as u64).to_le_bytes());
    let key = cipher::derive(
        pass.as_bytes(),
        &salt,
        cost.memory_kib,
        cost.iterations,
        cost.lanes,
    )
    .ok_or(VaultError::Internal)?;
    let sealed = cipher::seal(&key, &nonce, &v, &plain).ok_or(VaultError::Internal)?;
    v.extend_from_slice(&sealed);
    let file = zip::write(ENTRY, &v);
    // Prove the file opens before anyone relies on it.
    if open(&file, pass)?.data != *data {
        return Err(VaultError::Internal);
    }
    Ok(file)
}

pub fn open(file: &[u8], pass: &str) -> Result<Opened, VaultError> {
    use VaultError::Unreadable as Bad;
    if pass.len() > MAX_PASS {
        return Err(Bad);
    }
    let v = zip::read(file, ENTRY, MAX_PLAIN + HEADER + TAG).map_err(|_| Bad)?;
    if v.len() < HEADER + TAG || &v[..8] != MAGIC || v[8..12] != [1, 0, 1, 1] {
        return Err(Bad);
    }
    let word = |at: usize| u32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]]);
    let cost = Cost {
        memory_kib: word(12),
        iterations: word(16),
        lanes: word(20),
    };
    let len = u64::from(word(64)) | (u64::from(word(68)) << 32);
    if !cost.allowed() || len > MAX_PLAIN as u64 || len as usize + HEADER + TAG != v.len() {
        return Err(Bad);
    }
    let nonce: [u8; 24] = v[40..64].try_into().map_err(|_| Bad)?;
    let key = cipher::derive(
        pass.as_bytes(),
        &v[24..40],
        cost.memory_kib,
        cost.iterations,
        cost.lanes,
    )
    .ok_or(Bad)?;
    let plain = cipher::open(&key, &nonce, &v[..HEADER], &v[HEADER..]).ok_or(Bad)?;
    if plain.len() < 4 {
        return Err(Bad);
    }
    let created = DateTime::from_minutes(i64::from(u32::from_le_bytes([
        plain[0], plain[1], plain[2], plain[3],
    ])))
    .ok_or(Bad)?;
    let data = codec::decode(&plain[4..]).map_err(|_| Bad)?;
    Ok(Opened { data, created })
}
