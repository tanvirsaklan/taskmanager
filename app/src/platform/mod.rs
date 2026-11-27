//! Everything that needs the operating system, behind one JSON bridge:
//! Kotlin on Android, Swift on iOS, and a stub for the desktop preview.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};
use taskcore::reminders::Reminder;
use taskcore::{Date, DateTime, ThemePref};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android as bridge;

#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
use ios as bridge;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod host;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use host as bridge;

pub const IS_ANDROID: bool = cfg!(target_os = "android");

pub const REMINDER_LIMIT: usize = if cfg!(target_os = "android") {
    taskcore::reminders::ANDROID_LIMIT
} else {
    taskcore::reminders::IOS_LIMIT
};

fn call(request: Value) -> Result<Value, String> {
    let reply = bridge::invoke(&request.to_string())?;
    let mut reply: Value = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    Ok(reply.get_mut("ok").map(Value::take).unwrap_or(Value::Null))
}

fn op(name: &str) -> Result<Value, String> {
    call(json!({ "op": name }))
}

pub fn data_dir() -> Result<PathBuf, String> {
    op("data_dir")?
        .as_str()
        .map(PathBuf::from)
        .ok_or_else(|| "The storage location is unavailable.".to_owned())
}

/// The current local wall-clock time.
pub fn now() -> Result<DateTime, String> {
    let v = op("now")?;
    let field = |name: &str| v.get(name).and_then(Value::as_i64);
    let parsed = || {
        let date = Date::new(
            i32::try_from(field("year")?).ok()?,
            u8::try_from(field("month")?).ok()?,
            u8::try_from(field("day")?).ok()?,
        )?;
        DateTime::new(
            date,
            u8::try_from(field("hour")?).ok()?,
            u8::try_from(field("minute")?).ok()?,
        )
    };
    parsed().ok_or_else(|| "The device clock is outside the supported range.".to_owned())
}

/// `None` means the WebView follows the system theme by itself.
pub fn system_dark() -> Option<bool> {
    op("system_theme").ok()?.get("dark")?.as_bool()
}

/// Lets native chrome (status bar, dialogs) match a manual theme choice.
pub fn set_theme(theme: ThemePref) {
    let name = match theme {
        ThemePref::System => "system",
        ThemePref::Light => "light",
        ThemePref::Dark => "dark",
    };
    // Cosmetic only, so a failure is not reported.
    let _ = call(json!({ "op": "set_theme", "theme": name }));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotifyStatus {
    /// "granted", "denied", "prompt", "unknown" or "unsupported".
    pub permission: String,
    /// Whether alerts can fire at the exact minute (an Android setting).
    pub exact: bool,
}

pub fn notification_status() -> NotifyStatus {
    let v = op("notify_status").unwrap_or(Value::Null);
    NotifyStatus {
        permission: v.get("permission").and_then(Value::as_str).unwrap_or("unknown").to_owned(),
        exact: v.get("exact").and_then(Value::as_bool).unwrap_or(true),
    }
}

pub fn request_notifications() -> Result<(), String> {
    op("notify_request").map(drop)
}

pub fn open_exact_alarm_settings() -> Result<(), String> {
    op("exact_settings").map(drop)
}

pub fn test_notification() -> Result<(), String> {
    op("notify_test").map(drop)
}

/// Replaces all pending notifications with `items`.
pub fn sync_notifications(items: &[Reminder]) -> Result<(), String> {
    let items: Vec<Value> = items
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "title": r.title,
                "body": r.body,
                "year": r.at.date.year(),
                "month": r.at.date.month(),
                "day": r.at.date.day(),
                "hour": r.at.hour(),
                "minute": r.at.minute(),
            })
        })
        .collect();
    call(json!({ "op": "notify_sync", "items": items })).map(drop)
}

/// Waits for the open file dialog. `Ok(None)` means the user cancelled.
async fn picker_outcome() -> Result<Option<String>, String> {
    loop {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let v = op("picker_result")?;
        let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        match text("state").as_str() {
            "pending" => {}
            "done" => return Ok(Some(text("path"))),
            "error" => return Err(text("message")),
            _ => return Ok(None),
        }
    }
}

/// Lets the user choose where to save a file from app storage.
/// Returns `false` if cancelled.
pub async fn export_file(path: PathBuf, name: &str) -> Result<bool, String> {
    call(json!({ "op": "export_file", "path": path.to_string_lossy(), "name": name }))?;
    Ok(picker_outcome().await?.is_some())
}

/// Lets the user choose a file and returns a private copy of it.
pub async fn import_file(max_bytes: usize) -> Result<Option<PathBuf>, String> {
    call(json!({ "op": "import_file", "max_bytes": max_bytes }))?;
    Ok(picker_outcome().await?.map(PathBuf::from))
}
