//! Platform-independent rules of the task manager.
//!
//! No dependencies and no `unsafe`: dates, tasks, repetition, statistics,
//! reminder planning, serialisation, the backup container and local storage.

#![forbid(unsafe_code)]

pub mod codec;
pub mod crc32;
pub mod date;
pub mod model;
pub mod query;
pub mod recurrence;
pub mod reminders;
pub mod stats;
pub mod store;
pub mod vault;
pub mod zip;

pub use date::{Date, DateTime};
pub use model::{
    AppData, Priority, Record, Repeat, Settings, Status, Task, TaskDraft, TaskError, ThemePref,
};
pub use recurrence::Occurrence;
