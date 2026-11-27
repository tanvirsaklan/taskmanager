//! Desktop preview only: no notifications or file dialogs, and the clock is UTC.
//! Backups are written to `<data>/exports`; to restore, place a backup at
//! `<data>/restore.zip`.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use taskcore::DateTime;

static PICKER: Mutex<Option<Value>> = Mutex::new(None);

fn dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".taskmanager-preview")
}

fn picked(result: Result<PathBuf, String>) -> Value {
    let value = match result {
        Ok(path) => json!({ "state": "done", "path": path.to_string_lossy() }),
        Err(message) => json!({ "state": "error", "message": message }),
    };
    if let Ok(mut slot) = PICKER.lock() {
        *slot = Some(value);
    }
    Value::Bool(true)
}

pub fn invoke(request: &str) -> Result<String, String> {
    let request: Value = serde_json::from_str(request).map_err(|e| e.to_string())?;
    let text = |key: &str| request.get(key).and_then(Value::as_str).unwrap_or_default();
    let ok = match text("op") {
        "data_dir" => json!(dir().to_string_lossy()),
        "now" => {
            let seconds =
                SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
            let t = DateTime::from_minutes((seconds / 60) as i64);
            json!({
                "year": t.date.year(), "month": t.date.month(), "day": t.date.day(),
                "hour": t.hour(), "minute": t.minute(),
            })
        }
        "system_theme" => json!({ "dark": null }),
        "notify_status" => json!({ "permission": "unsupported", "exact": true }),
        "export_file" => {
            let exports = dir().join("exports");
            let target = exports.join(text("name"));
            picked(
                fs::create_dir_all(&exports)
                    .and_then(|()| fs::copy(text("path"), &target))
                    .map(|_| target)
                    .map_err(|e| e.to_string()),
            )
        }
        "import_file" => {
            let source = dir().join("restore.zip");
            let copy = dir().join("import.zip");
            picked(
                fs::copy(&source, &copy)
                    .map(|_| copy)
                    .map_err(|e| format!("{}: {e}", source.display())),
            )
        }
        "picker_result" => PICKER
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
            .unwrap_or_else(|| json!({ "state": "idle" })),
        _ => Value::Bool(true),
    };
    Ok(json!({ "ok": ok }).to_string())
}
