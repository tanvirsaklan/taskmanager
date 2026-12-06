//! Laptop preview (`dx serve --platform desktop`).
use super::NotifyStatus;
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf, String> {
    Ok(std::env::temp_dir().join("taskmanager-preview"))
}
pub fn notification_status() -> NotifyStatus {
    NotifyStatus::Unsupported
}
pub fn request_notifications() -> Result<(), String> {
    Err("Notifications are not available in the preview.".into())
}
pub fn show_notification(_id: i32, _title: &str, _body: &str) -> Result<(), String> {
    Err("Not available in the preview.".into())
}
pub fn save_file(bytes: &[u8], name: &str) -> Result<String, String> {
    let p = data_dir()?.join(name);
    std::fs::write(&p, bytes).map_err(|_| "The file could not be saved.".to_string())?;
    Ok(format!("Saved to {}", p.display()))
}
