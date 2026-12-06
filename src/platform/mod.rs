//! Every OS call. All Rust: JNI on Android, a laptop stub elsewhere.
use crate::domain::date::DateTime;
use dioxus::prelude::*;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android as os;

#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
use ios as os;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod host;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use host as os;

pub use os::{data_dir, notification_status, request_notifications, save_file, show_notification};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyStatus {
    Granted,
    Denied,
    Unsupported,
}

/// The phone's local wall-clock time, read from the page.
pub async fn now() -> Result<DateTime, String> {
    let v: Vec<i64> = document::eval("const d=new Date(); return [d.getFullYear(),d.getMonth()+1,d.getDate(),d.getHours(),d.getMinutes()];")
        .join()
        .await
        .map_err(|_| "The clock could not be read.".to_string())?;
    match v[..] {
        [y, m, d, h, min] => crate::domain::date::Date::new(y as i32, m as u32, d as u32)
            .and_then(|date| DateTime::new(date, h as u32, min as u32))
            .ok_or_else(|| "The phone's date is out of range.".to_string()),
        _ => Err("The clock could not be read.".into()),
    }
}

const READ_FILE: &str = r#"
const max = await dioxus.recv();
const input = document.getElementById("restore-file");
const file = input && input.files && input.files[0];
if (!file) { dioxus.send("!No file was chosen."); }
else if (file.size > max) { dioxus.send("!That file is too large."); }
else {
  try {
    for (let at = 0; at < file.size; at += 48000) {
      const bytes = new Uint8Array(await file.slice(at, at + 48000).arrayBuffer());
      let s = "";
      for (let i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
      dioxus.send(btoa(s));
    }
    dioxus.send("");
  } catch (e) { dioxus.send("!The file could not be read."); }
}
await dioxus.recv();
"#;

/// Reads the file chosen in the `#restore-file` input, in chunks, with a size limit.
pub async fn read_chosen_file(max: usize) -> Result<Vec<u8>, String> {
    let fail = |_| "The file could not be read.".to_string();
    let mut eval = document::eval(READ_FILE);
    eval.send(max).map_err(fail)?;
    let mut out = Vec::new();
    let result = loop {
        let chunk: String = eval.recv().await.map_err(fail)?;
        if chunk.is_empty() {
            break Ok(());
        }
        if let Some(msg) = chunk.strip_prefix('!') {
            break Err(msg.to_string());
        }
        match decode64(&chunk) {
            Some(b) if out.len() + b.len() <= max => out.extend(b),
            _ => break Err("The file could not be read.".to_string()),
        }
    };
    let _ = eval.send(true);
    result.map(|()| out)
}

fn decode64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().take_while(|&c| c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}
