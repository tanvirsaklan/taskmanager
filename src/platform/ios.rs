//! iOS is not implemented yet: storage works, notifications and backup files do not.
use super::NotifyStatus;
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library/Application Support/taskmanager"))
        .ok_or_else(|| "No app folder.".into())
}
pub fn notification_status() -> NotifyStatus {
    NotifyStatus::Unsupported
}
pub fn request_notifications() -> Result<(), String> {
    Err("Notifications are not available on iOS yet.".into())
}
pub fn show_notification(_id: i32, _title: &str, _body: &str) -> Result<(), String> {
    Err("Not available on iOS yet.".into())
}
pub fn save_file(_bytes: &[u8], _name: &str) -> Result<String, String> {
    Err("Saving backups is not available on iOS yet.".into())
}
