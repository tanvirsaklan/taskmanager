mod platform;
mod state;
mod ui;

pub use taskmanager::{backup, domain, report};

fn main() {
    dioxus::launch(ui::App);
}
