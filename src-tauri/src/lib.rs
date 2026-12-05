mod commands;
mod db;
mod error;
mod graph;
mod limits;
mod state;

pub use error::{AppError, AppErrorCode};

use commands::app_info::get_app_info;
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
        .invoke_handler(tauri::generate_handler![get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running WeivGraph");
}
