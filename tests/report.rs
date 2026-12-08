use taskmanager::domain::{date::Date, model::*};
use taskmanager::report::finance::{build, ReportKind};

fn sample() -> AppData {
    let mut d = AppData::default();
    d.settings.name = "Tester (A\\B) বাংলা".into();
    let salary = d
        .add_category(
            false,
            Category {
                id: 0,
                name: "Salary".into(),
                limit: 0,
            },
        )
        .unwrap();
    let side = d
        .add_category(
            false,
            Category {
                id: 0,
                name: "Side (work)".into(),
                limit: 0,
            },
        )
        .unwrap();
    let food = d
        .add_category(
            true,
            Category {
                id: 0,
                name: "Food & drink".into(),
                limit: 20_000,
            },
        )
        .unwrap();
    let rent = d
        .add_category(
            true,
            Category {
                id: 0,
                name: "Rent".into(),
                limit: 60_000,
            },
        )
        .unwrap();
    let fun = d
        .add_category(
            true,
            Category {
                id: 0,
                name: "Fun é".into(),
                limit: 0,
            },
        )
        .unwrap();
    let mut n = 0u64;
    for year in [2025, 2026] {
        for month in 1..=12u32 {
            let day = |x: u32| Date::new(year, month, x.min(28)).unwrap();
            let mut e = Entry::blank(day(1), salary);
            e.title = "Job (main)".into();
            e.amount = 300_000;
            e.note = "monthly pay".into();
            d.add_entry(false, e).unwrap();
            if month % 3 == 0 {
                let mut e = Entry::blank(day(9), side);
                e.title = "Freelance".into();
                e.amount = 45_050;
                d.add_entry(false, e).unwrap();
            }
            let mut e = Entry::blank(day(2), rent);
            e.title = "Rent".into();
            e.amount = 60_000 + if month == 6 { 5_000 } else { 0 };
            d.add_entry(true, e).unwrap();
            for k in 0..14u32 {
                n += 1;
                let cat = if k % 3 == 0 { fun } else { food };
                let mut e = Entry::blank(day(3 + k * 2), cat);
                e.title = format!("Item {n} (x) \\ \u{9ac}\u{9be}\u{982}");
                e.amount = 1_000 + (n as i64 * 137) % 2_300;
                e.note =
                    "a fairly long note that will need to be shortened to fit the column".into();
                d.add_entry(true, e).unwrap();
            }
        }
    }
    d
}

fn find_last(hay: &[u8], needle: &[u8]) -> usize {
    (0..=hay.len() - needle.len())
        .rev()
        .find(|&i| &hay[i..i + needle.len()] == needle)
        .unwrap()
}

fn check_structure(pdf: &[u8]) -> usize {
    assert!(pdf.starts_with(b"%PDF-1.4\n") && pdf.ends_with(b"%%EOF\n"));
    let tail = find_last(pdf, b"startxref\n") + 10;
    let start: usize = std::str::from_utf8(&pdf[tail..])
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let table = std::str::from_utf8(&pdf[start..tail]).unwrap();
    assert!(table.starts_with("xref\n0 "));
    let lines: Vec<&str> = table.lines().collect();
    let count: usize = lines[1].split(' ').nth(1).unwrap().parse().unwrap();
    for i in 1..count {
        let off: usize = lines[2 + i][..10].parse().unwrap();
        assert!(
            pdf[off..].starts_with(format!("{i} 0 obj\n").as_bytes()),
            "object {i}"
        );
    }
    count
}

#[test]
fn reports_are_valid_pdf() {
    let d = sample();
    let today = Date::new(2026, 12, 8).unwrap();
    for (kind, file) in [
        (ReportKind::LastMonth, "finance-report-2026-11.pdf"),
        (ReportKind::LastYear, "finance-report-2025.pdf"),
    ] {
        let (name, pdf) = build(&d, kind, today).unwrap();
        assert_eq!(name, file);
        let objects = check_structure(&pdf);
        assert!(objects >= 8, "{objects}");
        if let Ok(dir) = std::env::var("TM_PDF_OUT") {
            std::fs::write(std::path::Path::new(&dir).join(&name), &pdf).unwrap();
        }
    }
}

#[test]
fn empty_data_and_january_still_work() {
    let empty = AppData::default();
    for kind in [ReportKind::LastMonth, ReportKind::LastYear] {
        let (_, pdf) = build(&empty, kind, Date::new(2027, 1, 15).unwrap()).unwrap();
        check_structure(&pdf);
    }
    let (name, _) = build(
        &empty,
        ReportKind::LastMonth,
        Date::new(2027, 1, 15).unwrap(),
    )
    .unwrap();
    assert_eq!(name, "finance-report-2026-12.pdf");
    assert!(build(&empty, ReportKind::LastYear, Date::new(1970, 6, 1).unwrap()).is_err());
}
