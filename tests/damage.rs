use taskmanager::domain::{codec, date::DateTime, model::*, store};

fn sample() -> AppData {
    let now = DateTime::parse("2026-12-05", "09:30").unwrap();
    let mut d = AppData::default();
    d.settings.name = "Tester ✓".into();
    d.settings.alerts_checked = Some(now);
    let mut t = Task::blank(now, now);
    t.title = "task".into();
    t.category = "home".into();
    t.reminder = Some(now);
    let id = d.add_task(t).unwrap();
    d.set_task_status(id, Status::Done, now).unwrap();
    for c in Cadence::ALL {
        let mut r = Routine::blank(now);
        r.title = format!("routine {}", c.label());
        r.cadence = *c;
        let id = d.add_routine(r).unwrap();
        d.set_routine_done(id, now.date, true, now).unwrap();
    }
    let income = d
        .add_category(
            false,
            Category {
                id: 0,
                name: "Salary".into(),
                limit: 0,
            },
        )
        .unwrap();
    let food = d
        .add_category(
            true,
            Category {
                id: 0,
                name: "Food ✓".into(),
                limit: 12_345,
            },
        )
        .unwrap();
    let mut e = Entry::blank(now.date, income);
    e.title = "job".into();
    e.amount = 250_000;
    e.note = "monthly".into();
    d.add_entry(false, e).unwrap();
    let mut e = Entry::blank(now.date, food);
    e.title = "lunch".into();
    e.amount = 1_050;
    d.add_entry(true, e).unwrap();
    d
}

#[test]
fn codec_survives_damage() {
    let d = sample();
    let b = codec::encode(&d);
    assert_eq!(codec::decode(&b).unwrap(), d);
    for n in 0..b.len() {
        assert!(codec::decode(&b[..n]).is_err());
    }
    for i in 0..b.len() {
        for bit in 0..8 {
            let mut x = b.clone();
            x[i] ^= 1 << bit;
            let _ = codec::decode(&x);
        }
    }
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for n in 0..20_000 {
        let junk: Vec<u8> = (0..n % 300)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect();
        let _ = codec::decode(&junk);
    }
    let mut extra = b.clone();
    extra.push(0);
    assert!(codec::decode(&extra).is_err());
}

#[test]
fn frame_rejects_every_flip() {
    let f = store::frame(&codec::encode(&sample()));
    for i in 0..f.len() {
        let mut x = f.clone();
        x[i] ^= 1;
        assert!(store::unframe(&x).is_none());
    }
    for n in 0..f.len() {
        assert!(store::unframe(&f[..n]).is_none());
    }
}

#[test]
fn store_recovers_and_preserves_damaged_files() {
    let dir = std::env::temp_dir().join(format!("tm-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(store::load(&dir), store::Load::Fresh);
    let d = sample();
    store::save(&dir, &d).unwrap();
    store::save(&dir, &d).unwrap();
    std::fs::write(dir.join("tasks.db"), b"junk").unwrap();
    assert_eq!(store::load(&dir), store::Load::Recovered(d));
    std::fs::write(dir.join("tasks.bak"), b"junk").unwrap();
    assert_eq!(store::load(&dir), store::Load::Damaged);
    assert_eq!(store::load(&dir), store::Load::Damaged);
    std::fs::remove_dir_all(&dir).unwrap();
}
