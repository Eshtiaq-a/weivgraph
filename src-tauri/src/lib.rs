mod ai;
mod commands;
mod db;
mod error;
mod extract;
mod graph;
mod limits;
mod menu;
mod secrets;
mod state;
mod tray;

pub use error::{AppError, AppErrorCode};

use commands::{
    ai_analyze, ai_assist, ai_clear_credential, ai_credentials_status, ai_generate,
    ai_get_settings, ai_set_credential, ai_set_settings, ai_test_connection,
    ai_test_gemini_connection, ai_test_nim_connection, capture_screenshot, clipboard_read_input,
    export_save_image, get_app_info, graph_apply_patch, graph_get, graph_redo, graph_undo,
    project_create, project_delete, project_list, project_open, project_rename,
    project_set_default_view, source_create_note, source_delete, source_import,
    source_import_bytes, source_list, source_pick_and_import, source_preview,
};
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(desktop)]
    let builder = builder.menu(menu::build_menu).on_menu_event(|app, event| {
        let id = event.id().as_ref();
        if menu::is_known_menu_action(id) {
            let _ = app.emit("menu", id);
        }
    });

    builder
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|err| std::io::Error::other(format!("app data directory: {err}")))?;
            let path = db::workspace_database_path(&dir);
            let workspace = db::Workspace::open(&path)
                .map_err(|err| std::io::Error::other(err.message.clone()))?;
            app.manage(state::AppState::new(workspace, dir));
            #[cfg(desktop)]
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            project_create,
            project_list,
            project_open,
            project_rename,
            project_delete,
            project_set_default_view,
            graph_get,
            graph_apply_patch,
            graph_undo,
            graph_redo,
            source_create_note,
            source_import,
            source_import_bytes,
            source_pick_and_import,
            capture_screenshot,
            clipboard_read_input,
            source_list,
            source_preview,
            source_delete,
            ai_credentials_status,
            ai_set_credential,
            ai_clear_credential,
            ai_test_connection,
            ai_test_nim_connection,
            ai_test_gemini_connection,
            ai_get_settings,
            ai_set_settings,
            ai_analyze,
            ai_generate,
            ai_assist,
            export_save_image,
        ])
        .build(tauri::generate_context!())
        .expect("error while building WeivGraph")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } = event
            {
                tray::show_main_window(app_handle);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app_handle, event);
        });
}
