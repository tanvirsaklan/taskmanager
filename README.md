# Task Manager

A simple task manager for your phone, built with Rust and Dioxus. It works fully offline. No account, no server, no tracking.

## Download

Play Store: link coming soon.

## What it does

- Add tasks that happen once, daily, monthly or yearly
- Set a deadline and a reminder, both with date and time
- Mark each task as Not done, Ongoing or Done (every repeat is tracked on its own)
- Get notifications on your phone for reminders and deadlines
- See your weekly, monthly and yearly progress in charts
- Find tasks quickly with search, filters and sorting
- Set your name
- Use light or dark mode, or let it follow your phone
- Back up everything to an encrypted zip file

## Backup and restore

Go to Settings, then Backup, pick a passphrase (at least 10 characters) and save the zip file somewhere safe.

After reinstalling, restore from the first screen (or from Settings), select the zip file and enter the same passphrase. Your tasks, history and settings come back, and the reminders are set again.

Backups are encrypted with XChaCha20-Poly1305, with the key made from your passphrase using Argon2id. If the file is changed or damaged, the app rejects it.

## Things to know

- If you forget the passphrase, the backup can't be opened. There is no recovery.
- Uninstalling the app deletes your data, so make a backup first.
- A backup only has what was there when you made it.
- Data on the phone itself isn't encrypted by the app. It relies on your phone's own protection.
- On Android 12 and newer, tap "Allow exact alarms" under Settings, Notifications. Otherwise reminders can be late.

## Quick setup

You need:

- Rust 1.85 or newer
- Dioxus CLI 0.7.10
- Android Studio with the SDK and NDK, and JDK 17 or newer
- `ANDROID_HOME` and `ANDROID_NDK_HOME` set
- An emulator or phone with Android 8 or newer

Install the tools once:

```sh
cargo install dioxus-cli --version 0.7.10 --locked
rustup target add aarch64-linux-android x86_64-linux-android
```

From the project folder, run the tests:

```sh
cargo test -p taskcore -p taskcrypto
```

Then start the app:

```sh
cd app
dx serve --platform android
```

For iOS you need a Mac with Xcode:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd app
dx serve --platform ios
```

## Project layout

- `core/` has the task rules, repeats, charts data, backup format and storage
- `crypto/` has the encryption
- `app/` has the screens and the Android and iOS code
