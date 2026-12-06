mod platform;
mod state;
mod ui;

pub use taskmanager::{backup, domain};

fn main() {
    dioxus::launch(ui::App);
}
