use taskmanager::backup::{
    vault::{self, Cost, VaultError},
    zip,
};
use taskmanager::domain::{date::DateTime, model::AppData};

const PASS: &str = "correct horse battery";
fn when() -> DateTime {
    DateTime::parse("2026-12-05", "09:30").unwrap()
}

#[test]
fn round_trip_wrong_passphrase_and_tampering() {
    let d = AppData::default();
    let f = vault::create(&d, PASS, when(), Cost::MINIMUM).unwrap();
    let o = vault::open(&f, PASS).unwrap();
    assert_eq!((o.data, o.created), (d, when()));
    assert_eq!(
        vault::open(&f, "wrong passphrase").unwrap_err(),
        VaultError::Unreadable
    );
    for n in 0..f.len() {
        assert!(vault::open(&f[..n], PASS).is_err());
    }
    // Every bit of the vault, with the zip CRC repaired so the authentication itself is tested.
    let v = zip::read(&f, vault::ENTRY, vault::MAX_FILE).unwrap();
    for i in 0..v.len() {
        for bit in 0..8 {
            let mut x = v.clone();
            x[i] ^= 1 << bit;
            assert!(
                vault::open(&zip::write(vault::ENTRY, &x), PASS).is_err(),
                "byte {i} bit {bit}"
            );
        }
    }
    for i in 0..f.len() {
        let mut x = f.clone();
        x[i] ^= 1;
        assert!(vault::open(&x, PASS).is_err());
    }
}

#[test]
fn other_valid_cost_opens_and_weak_cost_is_refused() {
    let d = AppData::default();
    let cost = Cost {
        memory_kib: 20 * 1024,
        iterations: 3,
        lanes: 2,
    };
    assert!(vault::open(&vault::create(&d, PASS, when(), cost).unwrap(), PASS).is_ok());
    assert!(!Cost {
        memory_kib: 8,
        iterations: 1,
        lanes: 1
    }
    .allowed());
    assert!(!Cost {
        memory_kib: u32::MAX,
        iterations: 3,
        lanes: 1
    }
    .allowed());
    assert_eq!(
        vault::create(&d, "short", when(), Cost::MINIMUM).unwrap_err(),
        VaultError::Passphrase
    );
}
