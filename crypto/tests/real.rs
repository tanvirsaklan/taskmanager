//! The same container checks as in `taskcore`, with the real primitives.

use taskcore::vault::{create, open, VaultError};
use taskcore::{AppData, DateTime, Priority, Repeat, TaskDraft};
use taskcrypto::RustCrypto;

const PASS: &str = "correct horse battery";

fn sample() -> (AppData, DateTime) {
    let now = DateTime::parse("2026-11-26", "12:00").unwrap();
    let mut data = AppData::default();
    data.set_name("Test").unwrap();
    data.add_task(
        &TaskDraft {
            title: "Secret title".into(),
            notes: String::new(),
            category: "Home".into(),
            priority: Priority::High,
            repeat: Repeat::Monthly,
            deadline: now,
            reminder: Some(now),
        },
        now,
    )
    .unwrap();
    (data, now)
}

#[test]
fn round_trip_and_wrong_passphrase() {
    let (data, now) = sample();
    let file = create(&RustCrypto, PASS, &data, now).unwrap();
    assert_eq!(open(&RustCrypto, PASS, &file).unwrap().data, data);
    assert_eq!(
        open(&RustCrypto, "not the passphrase", &file),
        Err(VaultError::WrongPassphraseOrTampered)
    );
    assert!(!file.windows(12).any(|w| w == b"Secret title"), "plaintext leaked");
}

#[test]
fn backups_are_never_identical() {
    let (data, now) = sample();
    let a = create(&RustCrypto, PASS, &data, now).unwrap();
    let b = create(&RustCrypto, PASS, &data, now).unwrap();
    assert_ne!(a, b, "salt and nonce must be fresh");
}

#[test]
fn repaired_checksum_does_not_hide_tampering() {
    let (data, now) = sample();
    let file = create(&RustCrypto, PASS, &data, now).unwrap();
    let name = taskcore::vault::ENTRY_NAME;
    let container = taskcore::zip::read_single(&file, name, taskcore::vault::MAX_FILE).unwrap();
    // Salt, nonce, first ciphertext byte and last tag byte.
    for at in [24, 40, 72, container.len() - 1] {
        let mut forged = container.to_vec();
        forged[at] ^= 1;
        let forged = taskcore::zip::write_single(name, &forged).unwrap();
        assert_eq!(open(&RustCrypto, PASS, &forged), Err(VaultError::WrongPassphraseOrTampered));
    }
}
