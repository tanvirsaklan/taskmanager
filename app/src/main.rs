mod platform;
mod state;
mod ui;

#[cfg(all(feature = "desktop", not(feature = "mobile")))]
use dioxus::desktop::Config;
#[cfg(feature = "mobile")]
use dioxus::mobile::Config;

/// `viewport-fit=cover` lets the layout respect notches through CSS safe areas.
const INDEX: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>Task Manager</title>
</head>
<body><div id="main"></div></body>
</html>"#;

fn main() {
    dioxus::LaunchBuilder::new()
        .with_cfg(Config::new().with_custom_index(INDEX.to_owned()))
        .launch(ui::App);
}
