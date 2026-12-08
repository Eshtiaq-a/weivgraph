mod commands;
mod error;
mod secrets;

pub use error::{AppError, AppErrorCode};

use commands::app_info::get_app_info;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running WeivGraph");
}
