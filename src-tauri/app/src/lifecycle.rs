use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

pub const EVENT_FOCUS: &str = "single_instance.focus";

pub trait FocusTarget {
    fn unminimize(&self) -> bool;
    fn show(&self) -> bool;
    fn set_focus(&self) -> bool;
}

pub fn focus(target: &dyn FocusTarget) -> bool {
    if !target.unminimize() {
        return false;
    }
    if !target.show() {
        return false;
    }
    target.set_focus()
}

struct WindowTarget<R: Runtime> {
    window: WebviewWindow<R>,
}

impl<R: Runtime> FocusTarget for WindowTarget<R> {
    fn unminimize(&self) -> bool {
        self.window.unminimize().is_ok()
    }

    fn show(&self) -> bool {
        self.window.show().is_ok()
    }

    fn set_focus(&self) -> bool {
        self.window.set_focus().is_ok()
    }
}

pub fn on_second_instance<R: Runtime>(app: &AppHandle<R>) -> bool {
    match app.get_webview_window("main") {
        Some(window) => focus(&WindowTarget { window }),
        None => false,
    }
}

pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        let focused = on_second_instance(app);
        let _ = app.emit(EVENT_FOCUS, focused);
    })
}
