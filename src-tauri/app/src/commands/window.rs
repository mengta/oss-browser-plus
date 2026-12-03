use osb_core::Envelope;
use tauri::{Emitter, WebviewWindow, Wry};

pub const EVENT_MAXIMIZED_CHANGED: &str = "window:maximized-changed";

pub const REGISTERED_COMMANDS: &[&str] = &[
    "system_minimize_window",
    "system_toggle_maximize_window",
    "system_close_window",
    "system_is_window_maximized",
];

pub fn next_maximized(current: bool) -> bool {
    !current
}

#[tauri::command]
pub fn system_minimize_window(window: WebviewWindow<Wry>) -> Envelope<bool> {
    Envelope::ok(window.minimize().is_ok())
}

#[tauri::command]
pub fn system_toggle_maximize_window(window: WebviewWindow<Wry>) -> Envelope<bool> {
    let current = window.is_maximized().unwrap_or(false);
    let next = next_maximized(current);
    let applied = if next {
        window.maximize().is_ok()
    } else {
        window.unmaximize().is_ok()
    };
    if applied {
        let _ = window.emit(EVENT_MAXIMIZED_CHANGED, next);
    }
    Envelope::ok(applied && next)
}

#[tauri::command]
pub fn system_close_window(window: WebviewWindow<Wry>) -> Envelope<bool> {
    Envelope::ok(window.close().is_ok())
}

#[tauri::command]
pub fn system_is_window_maximized(window: WebviewWindow<Wry>) -> Envelope<bool> {
    Envelope::ok(window.is_maximized().unwrap_or(false))
}
