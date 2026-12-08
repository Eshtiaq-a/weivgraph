mod ai;
mod commands;
mod db;
mod error;
mod extract;
mod graph;
mod limits;
mod secrets;
mod state;

pub use error::{AppError, AppErrorCode};

use commands::{
    ai_analyze, ai_clear_credential, ai_credentials_status, ai_get_settings, ai_set_credential,
    ai_set_settings, ai_test_connection, ai_test_gemini_connection, ai_test_nim_connection,
    get_app_info, graph_apply_patch, graph_get, graph_redo, graph_undo, project_create,
    project_delete, project_list, project_open, project_rename, project_set_default_view,
    source_create_note, source_delete, source_import, source_list,
};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|err| std::io::Error::other(format!("app data directory: {err}")))?;
            let path = db::workspace_database_path(&dir);
            let workspace = db::Workspace::open(&path)
                .map_err(|err| std::io::Error::other(err.message.clone()))?;
            app.manage(state::AppState::new(workspace));
            Ok(())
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
            source_list,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running WeivGraph");
}
