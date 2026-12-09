pub(crate) mod ai;
mod app_info;
mod boundary;
mod capture;
mod graph;
mod parse;
mod projects;
mod sources;

use std::sync::MutexGuard;

use crate::db::Workspace;
use crate::error::{AppError, AppErrorCode};
use crate::graph::History;
use crate::state::AppState;

#[allow(unused_imports)]
pub use ai::{
    ai_analyze, ai_assist, ai_clear_credential, ai_credentials_status, ai_generate,
    ai_get_settings, ai_set_credential, ai_set_settings, ai_test_connection,
    ai_test_gemini_connection, ai_test_nim_connection,
};
pub use app_info::get_app_info;
pub use capture::{capture_screenshot, clipboard_read_input, export_save_image};
pub use graph::{graph_apply_patch, graph_get, graph_redo, graph_undo};
pub use projects::{
    project_create, project_delete, project_list, project_open, project_rename,
    project_set_default_view,
};
pub use sources::{
    source_create_note, source_delete, source_import, source_import_bytes, source_list,
    source_pick_and_import, source_preview,
};

pub(crate) fn reject(err: AppError) -> String {
    err.to_invoke_string()
}

pub(crate) async fn run_blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| {
            reject(AppError::new(
                AppErrorCode::Internal,
                format!("background task failed: {err}"),
            ))
        })?
        .map_err(reject)
}

pub(crate) fn lock_workspace(state: &AppState) -> MutexGuard<'_, Workspace> {
    state
        .workspace
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn lock_history(state: &AppState) -> MutexGuard<'_, History> {
    state
        .history
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn lock_secrets(
    state: &AppState,
) -> MutexGuard<'_, Box<dyn crate::secrets::SecretStore>> {
    state
        .secrets
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn lock_ai_settings(state: &AppState) -> MutexGuard<'_, crate::ai::AiSettings> {
    state
        .ai_settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
