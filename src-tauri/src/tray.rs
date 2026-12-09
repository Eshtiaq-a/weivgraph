//! Native macOS / desktop menu bar status icon (system tray).
//! Lets users summon WeivGraph, paste anything from the clipboard, capture a
//! screenshot, or jot a quick note straight from the top menu bar.

#[cfg(desktop)]
use tauri::image::Image;
#[cfg(desktop)]
use tauri::menu::{MenuBuilder, MenuItem};
#[cfg(desktop)]
use tauri::tray::TrayIconBuilder;
#[cfg(desktop)]
use tauri::{AppHandle, Emitter, Manager, Runtime};

#[cfg(desktop)]
const TRAY_ID: &str = "weivgraph-tray";
#[cfg(desktop)]
const TRAY_ICON_BYTES: &[u8] = include_bytes!("../icons/tray-template.png");

#[cfg(desktop)]
pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(desktop)]
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "tray_open", "Open WeivGraph", true, None::<&str>)?;
    let paste = MenuItem::with_id(
        app,
        "tray_paste_clipboard",
        "Paste from Clipboard",
        true,
        None::<&str>,
    )?;
    let capture_region = MenuItem::with_id(
        app,
        "capture_region",
        "Capture Screen Region",
        true,
        Some("CmdOrCtrl+Shift+2"),
    )?;
    let capture_window = MenuItem::with_id(
        app,
        "capture_window",
        "Capture Window",
        true,
        Some("CmdOrCtrl+Alt+2"),
    )?;
    let quick_note = MenuItem::with_id(
        app,
        "quick_note",
        "Quick Note…",
        true,
        Some("CmdOrCtrl+Shift+N"),
    )?;
    let import_files = MenuItem::with_id(
        app,
        "import_files",
        "Import Files…",
        true,
        Some("CmdOrCtrl+O"),
    )?;
    let quit = MenuItem::with_id(
        app,
        "tray_quit",
        "Quit WeivGraph",
        true,
        Some("CmdOrCtrl+Q"),
    )?;

    let menu = MenuBuilder::new(app)
        .item(&open)
        .separator()
        .item(&paste)
        .item(&capture_region)
        .item(&capture_window)
        .item(&quick_note)
        .item(&import_files)
        .separator()
        .item(&quit)
        .build()?;

    let icon = Image::from_bytes(TRAY_ICON_BYTES)?;
    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("WeivGraph — Visual Knowledge Workspace")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "tray_open" => show_main_window(app),
                "tray_quit" => app.exit(0),
                "tray_paste_clipboard" => {
                    show_main_window(app);
                    let _ = app.emit("menu", "paste_input");
                }
                "capture_region" | "capture_window" => {
                    let _ = app.emit("menu", id);
                }
                "quick_note" | "import_files" => {
                    show_main_window(app);
                    let _ = app.emit("menu", id);
                }
                _ => {}
            }
        });

    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon);

    let _tray = builder.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn tray_template_icon_is_valid_png() {
        let bytes = include_bytes!("../icons/tray-template.png");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(bytes.len() > 64);
    }
}
