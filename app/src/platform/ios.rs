//! Call into `native/ios/Sources/TaskBridge.swift`.

use std::sync::OnceLock;

mod swift {
    #[manganis::ffi("native/ios")]
    extern "Swift" {
        pub type TaskBridge;
        pub fn invoke(this: &TaskBridge, request: String) -> String;
    }
}

static BRIDGE: OnceLock<Result<swift::TaskBridge, &'static str>> = OnceLock::new();

pub fn invoke(request: &str) -> Result<String, String> {
    let bridge = BRIDGE.get_or_init(swift::TaskBridge::new).as_ref().map_err(|e| e.to_string())?;
    swift::invoke(bridge, request.to_owned()).map_err(|e| e.to_string())
}
