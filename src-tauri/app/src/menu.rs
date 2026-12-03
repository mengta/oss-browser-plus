use tauri::{AppHandle, Runtime};

pub struct MenuGroup {
    pub title: &'static str,
    pub items: &'static [&'static str],
}

pub const GROUPS: &[MenuGroup] = &[
    MenuGroup {
        title: "app",
        items: &["about", "hide", "quit"],
    },
    MenuGroup {
        title: "edit",
        items: &["undo", "copy", "paste"],
    },
    MenuGroup {
        title: "window",
        items: &["minimize", "zoom"],
    },
];

#[cfg(target_os = "macos")]
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::menu::Menu<R>> {
    use tauri::menu::{Menu, PredefinedMenuItem, Submenu};

    let about_text = format!("关于 {}", crate::branding::APP_TITLE);
    let hide_text = format!("隐藏 {}", crate::branding::APP_TITLE);
    let quit_text = format!("退出 {}", crate::branding::APP_TITLE);

    let about = PredefinedMenuItem::about(app, Some(&about_text), None)?;
    let hide = PredefinedMenuItem::hide(app, Some(&hide_text))?;
    let quit = PredefinedMenuItem::quit(app, Some(&quit_text))?;
    let app_menu = Submenu::with_items(app, "应用", true, &[&about, &hide, &quit])?;

    let undo = PredefinedMenuItem::undo(app, Some("撤销"))?;
    let copy = PredefinedMenuItem::copy(app, Some("复制"))?;
    let paste = PredefinedMenuItem::paste(app, Some("粘贴"))?;
    let edit_menu = Submenu::with_items(app, "编辑", true, &[&undo, &copy, &paste])?;

    let minimize = PredefinedMenuItem::minimize(app, Some("最小化"))?;
    let zoom = PredefinedMenuItem::maximize(app, Some("缩放"))?;
    let window_menu = Submenu::with_items(app, "窗口", true, &[&minimize, &zoom])?;

    Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu])
}

#[cfg(target_os = "macos")]
pub fn install<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.set_menu(build(app)?)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn install<R: Runtime>(_app: &AppHandle<R>) -> tauri::Result<()> {
    Ok(())
}
