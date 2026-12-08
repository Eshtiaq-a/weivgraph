use serde::Deserialize;
use serde_json::Value;
use tauri::State;

use crate::db::model::{IngestionResult, Source};
use crate::db::repo::sources;
use crate::state::AppState;

use super::parse::parse;
use super::projects::Deleted;
use super::{lock_workspace, reject};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateNoteRequest {
    project_id: String,
    title: String,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectIdRequest {
    project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportRequest {
    project_id: String,
    paths: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SourceIdRequest {
    source_id: String,
}

#[tauri::command]
pub fn source_create_note(
    state: State<'_, AppState>,
    request: Value,
) -> Result<IngestionResult, String> {
    let request: CreateNoteRequest = parse(request).map_err(reject)?;
    let mut workspace = lock_workspace(&state);
    sources::create_note(
        workspace.connection_mut(),
        &request.project_id,
        &request.title,
        &request.text,
    )
    .map_err(reject)
}

#[tauri::command]
pub fn source_import(
    state: State<'_, AppState>,
    request: Value,
) -> Result<Vec<IngestionResult>, String> {
    let request: ImportRequest = parse(request).map_err(reject)?;
    let mut workspace = lock_workspace(&state);
    sources::import_paths(
        workspace.connection_mut(),
        &request.project_id,
        &request.paths,
    )
    .map_err(reject)
}

#[tauri::command]
pub fn source_list(state: State<'_, AppState>, request: Value) -> Result<Vec<Source>, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    sources::list_for_project(workspace.connection(), &request.project_id).map_err(reject)
}

#[tauri::command]
pub fn source_delete(state: State<'_, AppState>, request: Value) -> Result<Deleted, String> {
    let request: SourceIdRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    sources::delete(workspace.connection(), &request.source_id).map_err(reject)?;
    Ok(Deleted { deleted: true })
}
