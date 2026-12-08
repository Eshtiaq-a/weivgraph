mod ai;
mod app_info;
mod boundary;
mod graph;
mod parse;
mod projects;
mod sources;

use std::sync::MutexGuard;

use crate::db::Workspace;
use crate::error::AppError;
use crate::graph::History;
use crate::state::AppState;

#[allow(unused_imports)]
pub use ai::{
    ai_analyze, ai_clear_credential, ai_credentials_status, ai_get_settings, ai_set_credential,
    ai_set_settings, ai_test_connection, ai_test_gemini_connection, ai_test_nim_connection,
};
pub use app_info::get_app_info;
pub use graph::{graph_apply_patch, graph_get, graph_redo, graph_undo};
pub use projects::{
    project_create, project_delete, project_list, project_open, project_rename,
    project_set_default_view,
};
pub use sources::{source_create_note, source_delete, source_import, source_list};

pub(crate) fn reject(err: AppError) -> String {
    err.to_invoke_string()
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

pub(crate) fn lock_nim(state: &AppState) -> MutexGuard<'_, crate::ai::NimProvider> {
    state
        .nim
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn lock_gemini(state: &AppState) -> MutexGuard<'_, crate::ai::GeminiProvider> {
    state
        .gemini
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn lock_ai_settings(state: &AppState) -> MutexGuard<'_, crate::ai::AiSettings> {
    state
        .ai_settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
