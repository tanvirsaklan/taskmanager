//! Serialisation, ZIP, vault and storage. `FakeCrypto` is NOT encryption: it
//! only lets the container logic be tested without third-party crates. The real
//! primitives are tested in the `taskcrypto` crate.

mod common;
use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use common::*;
use taskcore::codec;
use taskcore::store::{load, save, Loaded};
use taskcore::vault::*;
use taskcore::*;

fn sample() -> AppData {
    let mut data = AppData { onboarded: true, ..AppData::default() };
    data.set_name("রহিম").unwrap();
    data.settings.theme = ThemePref::Dark;
    data.settings.week_start = 5;
    let now = dt("2026-11-26 12:00");
    let mut a = draft("Walk ✓", Repeat::Daily, "2026-11-26 18:00");
    a.notes = "two\nlines".into();
    a.category = "Health".into();
    a.priority = Priority::High;
    a.reminder = Some(dt("2026-11-26 17:00"));
    let id = data.add_task(&a, now).unwrap();
    data.set_status(id, d("2026-11-26"), Status::Done, now).unwrap();
    data.add_task(&draft("Tax", Repeat::Yearly, "2027-06-30 23:59"), now).unwrap();
    data
}

#[derive(Default)]
struct FakeCrypto {
    calls: Cell<u8>,
    derived: Cell<u32>,
}

fn mix(parts: &[&[u8]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in parts {
        for &b in (p.len() as u64).to_le_bytes().iter().chain(p.iter()) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

fn stream(key: u64, nonce: &[u8], data: &[u8]) -> Vec<u8> {
    data.iter()
        .enumerate()
        .map(|(i, &b)| b ^ mix(&[&key.to_le_bytes(), nonce, &(i as u64).to_le_bytes()]) as u8)
        .collect()
}

impl Crypto for FakeCrypto {
    type Key = u64;
    type Plain = Vec<u8>;
    fn random(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        self.calls.set(self.calls.get() + 1);
        buf.fill(self.calls.get());
        Ok(())
    }
    fn derive_key(&self, p: &[u8], s: &[u8; 16], k: KdfParams) -> Result<u64, CryptoError> {
        self.derived.set(self.derived.get() + 1);
        Ok(mix(&[p, s, &k.memory_kib.to_le_bytes(), &k.iterations.to_le_bytes()]))
    }
    fn seal(&self, k: &u64, n: &[u8; 24], aad: &[u8], p: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut out = stream(*k, n, p);
        let tag = mix(&[&k.to_le_bytes(), n, aad, &out]).to_le_bytes();
        out.extend_from_slice(&tag);
        out.extend_from_slice(&tag);
        Ok(out)
    }
    fn open(&self, k: &u64, n: &[u8; 24], aad: &[u8], c: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (body, tag) = c.split_at(c.len().checked_sub(16).ok_or(CryptoError)?);
        let want = mix(&[&k.to_le_bytes(), n, aad, body]).to_le_bytes();
        if tag[..8] != want || tag[8..] != want {
            return Err(CryptoError);
        }
        Ok(stream(*k, n, body))
    }
    fn wipe(&self, buf: &mut Vec<u8>) {
        buf.fill(0);
        buf.clear();
    }
}

const PASS: &str = "correct horse battery";

#[test]
fn codec_round_trip_and_strictness() {
    let data = sample();
    let at = dt("2026-11-26 12:34");
    let bytes = codec::encode(&data, at);
    assert_eq!(codec::decode(&bytes).unwrap(), (data, at));
    for n in 0..bytes.len() {
        assert!(codec::decode(&bytes[..n]).is_err(), "truncated at {n}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(codec::decode(&longer), Err(codec::CodecError::TrailingBytes));
}

#[test]
fn codec_never_panics_or_accepts_nonsense_on_mutation() {
    let bytes = codec::encode(&sample(), dt("2026-11-26 12:34"));
    for i in 0..bytes.len() {
        for value in [0u8, 1, 2, 7, 0x7f, 0x80, 0xff] {
            let mut m = bytes.clone();
            m[i] = value;
            if let Ok((data, at)) = codec::decode(&m) {
                // Whatever is accepted must be internally consistent.
                assert_eq!(codec::decode(&codec::encode(&data, at)).unwrap().0, data);
                let _ = data.occurrences(d("2026-01-01"), d("2027-12-31"));
                let _ = taskcore::reminders::plan(&data, at, 60);
            }
        }
    }
}

#[test]
fn backup_restores_everything() {
    let crypto = FakeCrypto::default();
    let data = sample();
    let file = create(&crypto, PASS, &data, dt("2026-11-26 12:34")).unwrap();
    let restored = open(&crypto, PASS, &file).unwrap();
    assert_eq!(restored.data, data);
    assert_eq!(restored.created, dt("2026-11-26 12:34"));
    assert_eq!(
        open(&crypto, "wrong passphrase!", &file),
        Err(VaultError::WrongPassphraseOrTampered)
    );
}

#[test]
fn every_flipped_bit_and_truncation_is_rejected() {
    let crypto = FakeCrypto::default();
    let data = sample();
    let file = create(&crypto, PASS, &data, dt("2026-11-26 12:34")).unwrap();
    for i in 0..file.len() {
        for bit in 0..8 {
            let mut m = file.clone();
            m[i] ^= 1 << bit;
            match open(&crypto, PASS, &m) {
                Err(_) => {}
                // Cosmetic ZIP fields (versions, timestamps) carry no data.
                Ok(b) => assert_eq!(b.data, data, "byte {i} bit {bit} changed the result"),
            }
        }
    }
    for n in 0..file.len() {
        assert!(open(&crypto, PASS, &file[..n]).is_err(), "truncated at {n}");
    }
    let mut longer = file.clone();
    longer.push(0);
    assert!(open(&crypto, PASS, &longer).is_err());
}

/// Rebuilds a valid ZIP (correct CRC) around a tampered container.
fn tamper(file: &[u8], change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut c = taskcore::zip::read_single(file, ENTRY_NAME, MAX_FILE).unwrap().to_vec();
    change(&mut c);
    taskcore::zip::write_single(ENTRY_NAME, &c).unwrap()
}

#[test]
fn deliberate_tampering_with_a_repaired_checksum_is_rejected() {
    let crypto = FakeCrypto::default();
    let file = create(&crypto, PASS, &sample(), dt("2026-11-26 12:34")).unwrap();
    let len = taskcore::zip::read_single(&file, ENTRY_NAME, MAX_FILE).unwrap().len();
    for i in 0..len {
        let forged = tamper(&file, |c| c[i] ^= 1);
        assert!(open(&crypto, PASS, &forged).is_err(), "container byte {i}");
    }
}

#[test]
fn hostile_settings_are_refused_before_key_derivation() {
    let crypto = FakeCrypto::default();
    let file = create(&crypto, PASS, &sample(), dt("2026-11-26 12:34")).unwrap();
    let before = crypto.derived.get();
    let huge = tamper(&file, |c| c[12..16].copy_from_slice(&u32::MAX.to_le_bytes()));
    let weak = tamper(&file, |c| c[12..16].copy_from_slice(&8u32.to_le_bytes()));
    let slow = tamper(&file, |c| c[16..20].copy_from_slice(&1_000_000u32.to_le_bytes()));
    let long = tamper(&file, |c| c[64..72].copy_from_slice(&u64::MAX.to_le_bytes()));
    let newer = tamper(&file, |c| c[8] = 2);
    for bad in [huge, weak, slow] {
        assert_eq!(open(&crypto, PASS, &bad), Err(VaultError::Damaged));
    }
    assert_eq!(open(&crypto, PASS, &long), Err(VaultError::TooLarge));
    assert_eq!(open(&crypto, PASS, &newer), Err(VaultError::UnsupportedVersion));
    assert_eq!(crypto.derived.get(), before);
    assert_eq!(open(&crypto, PASS, b"hello"), Err(VaultError::NotABackup));
    assert_eq!(open(&crypto, PASS, &vec![0; MAX_FILE + 1]), Err(VaultError::TooLarge));
}

struct DeadRandom(FakeCrypto);

impl Crypto for DeadRandom {
    type Key = u64;
    type Plain = Vec<u8>;
    fn random(&self, _: &mut [u8]) -> Result<(), CryptoError> {
        Ok(())
    }
    fn derive_key(&self, p: &[u8], s: &[u8; 16], k: KdfParams) -> Result<u64, CryptoError> {
        self.0.derive_key(p, s, k)
    }
    fn seal(&self, k: &u64, n: &[u8; 24], a: &[u8], p: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.0.seal(k, n, a, p)
    }
    fn open(&self, k: &u64, n: &[u8; 24], a: &[u8], c: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.0.open(k, n, a, c)
    }
    fn wipe(&self, buf: &mut Vec<u8>) {
        self.0.wipe(buf)
    }
}

#[test]
fn weak_passphrases_and_dead_random_source() {
    let at = dt("2026-11-26 12:34");
    for weak in ["", "short", "aaaaaaaaaaaa"] {
        assert_eq!(
            create(&FakeCrypto::default(), weak, &sample(), at),
            Err(VaultError::WeakPassphrase)
        );
    }
    assert_eq!(
        create(&DeadRandom(FakeCrypto::default()), PASS, &sample(), at),
        Err(VaultError::Crypto)
    );
}

/// Writes a sample archive so other ZIP tools can be checked against it.
#[test]
fn export_sample_for_external_zip_check() {
    if let Ok(path) = std::env::var("TASKCORE_ZIP_OUT") {
        let file = create(&FakeCrypto::default(), PASS, &sample(), dt("2026-11-26 12:34")).unwrap();
        fs::write(path, file).unwrap();
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("taskcore-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn storage_survives_damage() {
    let dir = scratch("damage");
    let now = dt("2026-11-26 12:00");
    assert_eq!(load(&dir).unwrap(), Loaded::Fresh);
    let first = sample();
    save(&dir, &first, now).unwrap();
    let mut second = first.clone();
    second.set_name("Second").unwrap();
    save(&dir, &second, now).unwrap();
    assert_eq!(load(&dir).unwrap(), Loaded::Ok(second.clone()));

    let mut bytes = fs::read(dir.join("tasks.db")).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(dir.join("tasks.db"), &bytes).unwrap();
    assert_eq!(load(&dir).unwrap(), Loaded::Recovered(first.clone()));
    assert!(dir.join("tasks.db.1.damaged").exists());

    // Saving after recovery must keep the good backup until the new file exists.
    save(&dir, &first, now).unwrap();
    assert_eq!(load(&dir).unwrap(), Loaded::Ok(first));

    fs::write(dir.join("tasks.db"), b"junk").unwrap();
    fs::write(dir.join("tasks.bak"), b"junk").unwrap();
    assert_eq!(load(&dir).unwrap(), Loaded::Damaged);
    assert!(!dir.join("tasks.db").exists() && !dir.join("tasks.bak").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn interrupted_first_save() {
    let dir = scratch("first");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("tasks.tmp"), b"TMDA").unwrap();
    assert_eq!(load(&dir).unwrap(), Loaded::Fresh);
    fs::remove_dir_all(&dir).unwrap();
}
