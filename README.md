# Task manager (offline, Dioxus)

Minimum: Android 11 (API 30), including 32-bit Android Go.

## Status: read this first

| Part | State |
|---|---|
| `src/domain` (dates, repeats, reminders, statistics, storage) | Compiled; unit and damage tests passed; clippy clean |
| `src/backup/zip.rs` | Tested, and its output opened with Python's `zipfile` |
| `src/backup/vault.rs` | Compiles against a stand-in cipher. `tests/backup.rs` has **not** been run |
| `cipher.rs`, `platform`, `state.rs`, `ui` | **Never compiled** (no crates or Android SDK where this was written). Expect some compile errors |
| APK, emulator, phone | **Not built or tested** |
| iOS | **Not implemented**: notifications and saving backups return an error; file restore does not open (Dioxus issue 5135); nothing was compiled |

This is not production ready.

## Requirements

1. Completely offline.
2. Encrypted backup, downloaded as a zip file.
3. After a reinstall, uploading the encrypted zip restores all data automatically.
4. Each task has a repeat pattern: once, daily, monthly, yearly.
5. Each task has a deadline (date and time) and a reminder (date and time).
6. Each task is Not done, Ongoing or Done.
7. Encryption and decryption must be secure and resist corruption and tampering attacks.
8. Several charts for weekly, monthly and yearly goal achievement.
9. Data is easy to find and manage.
10. The user can set their name.
11. Dark and light mode, following the system.
12. On-device notifications for alerts.

## Tasks and routines

There are two kinds of item.

- **Task**: a title, one deadline (date and time), one optional reminder (date and time), status Not done / On-going / Done.
- **Routine**: repeats daily (time), weekly (weekdays and time) or monthly (dates and time). A date past a short month's end, such as the 31st in April, uses the last day. A routine is Active or Inactive; only active routines alert and appear on Home.

Pages: **Home** (today's routines with Daily/Weekly/Monthly filter, then open tasks by nearest deadline; done and past-deadline tasks are hidden), **Tasks** (Completed, On-going, Not done; newest deadline first), **Routines** (Daily, Weekly, Monthly; active first), **Insights** (separate charts for Tasks and Routines), **Settings** (unchanged).

Data format is schema 3. Older data and backups (schemas 1 and 2) are converted when opened: once and yearly items become tasks (yearly loses its repetition); daily, weekly and monthly items become routines keeping their checked days. Older app versions cannot read schema 3.

## Differences from the build guide

- Minimum Android is 11, so there is no Android 8-10 storage path or permission.
- No `AlarmManager`: without a native receiver it cannot deliver anything.
- The project was written by hand because `dx` was unavailable. It has no `Cargo.lock` yet.
- Layouts of the first two versions' screens and (for the redesign) Home, Tasks, Routines, routine editor and routine Insights were checked as static HTML copies in Chromium at 320 and 360 px, light and dark. This did not run the Dioxus code; SVG charts and other screens were not checked. The pickers were not compared with Python's `calendar`.
- `src/lib.rs` exposes the pure modules to the tests.

## Build

Needs Rust, Android SDK (platform 35), NDK, JDK 17+, `ANDROID_HOME` and `ANDROID_NDK_HOME`.

```sh
cargo install dioxus-cli --version 0.7.10 --locked
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo test
dx build --android
dx serve --platform android                                              # emulator
dx serve --platform android --device --target armv7-linux-androideabi    # 32-bit Go phone
dx bundle --android --release --target armv7-linux-androideabi           # release, 32-bit
dx bundle --android --release --target aarch64-linux-android             # release, 64-bit
```

Run from this folder. Set up signing before publishing.

## Check on a phone

Add each repeat type; get a notification while the app is open; reopen after a reminder passed and see the banner;
allow the permission prompt on Android 13+ and confirm the app still responds; create a backup, find it in Downloads,
reinstall, restore; change one byte of a backup and confirm it is rejected; try dark mode, large fonts and gesture navigation.

## Limits

- A forgotten passphrase cannot be recovered.
- Uninstalling deletes the data unless a backup was made.
- Local data is not encrypted by the app; it relies on the phone's protection.
- A backup is a snapshot.
- Android cannot deliver an alert while the app is closed or paused. Late alerts appear when it runs again.
- The INTERNET permission is declared only because the app's own WebView talks to it over localhost.


## Finance (income and expenses)

- Finance tab: income and expense entries (name or source, category, amount, note), income categories (name) and expense categories (name and optional max amount per month). Amounts are stored as whole cents and always show two decimals.
- Limits never block spending. At 80% of a category's monthly limit it turns yellow, at 100% red, with a text label as well as the colour. A notification is sent offline when a category first reaches each level (while the app is running; there is no background service).
- Insights > Money: income vs expenses, savings, category bars, monthly limit bars, and a table.
- Finance > "Export last month / last year finance report": builds a PDF on the phone (category tables, charts, all income and expense rows, savings, and an analysis table plus paragraphs). Text outside Latin-1 prints as "?" because the PDF uses the built-in Helvetica font.
- Navigation uses Material Icons (Apache License 2.0) with accessible labels.
- Backup file schema is now 4. Older backups (1 to 3) still restore.
