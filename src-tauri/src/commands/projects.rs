use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::db::model::{Project, ProjectSnapshot, ProjectSummary};
use crate::db::repo::{projects, settings};
use crate::error::AppError;
use crate::graph::{self, History};
use crate::state::AppState;

use super::parse::parse;
use super::{lock_history, lock_workspace, reject};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectCreateRequest {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectIdRequest {
    project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectRenameRequest {
    project_id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectViewRequest {
    project_id: String,
    view_mode: String,
}

#[derive(Debug, Serialize)]
pub struct Deleted {
    pub deleted: bool,
}

#[tauri::command]
pub fn project_create(state: State<'_, AppState>, request: Value) -> Result<Project, String> {
    let request: ProjectCreateRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    projects::create(workspace.connection(), &request.name).map_err(reject)
}

#[tauri::command]
pub fn project_list(state: State<'_, AppState>) -> Result<Vec<ProjectSummary>, String> {
    let workspace = lock_workspace(&state);
    projects::list(workspace.connection()).map_err(reject)
}

#[tauri::command]
pub fn project_open(state: State<'_, AppState>, request: Value) -> Result<ProjectSnapshot, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    graph::open_project(workspace.connection(), &request.project_id).map_err(reject)
}

#[tauri::command]
pub fn project_rename(state: State<'_, AppState>, request: Value) -> Result<Project, String> {
    let request: ProjectRenameRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    projects::rename(workspace.connection(), &request.project_id, &request.name).map_err(reject)
}

#[tauri::command]
pub fn project_delete(state: State<'_, AppState>, request: Value) -> Result<Deleted, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let mut history = lock_history(&state);
    let workspace = lock_workspace(&state);
    delete_project(workspace.connection(), &mut history, &request.project_id).map_err(reject)?;
    Ok(Deleted { deleted: true })
}

#[tauri::command]
pub fn project_set_default_view(
    state: State<'_, AppState>,
    request: Value,
) -> Result<Project, String> {
    let request: ProjectViewRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    settings::set_default_view(
        workspace.connection(),
        &request.project_id,
        &request.view_mode,
    )
    .map_err(reject)
}

pub(crate) fn delete_project(
    conn: &rusqlite::Connection,
    history: &mut History,
    project_id: &str,
) -> Result<(), AppError> {
    projects::delete(conn, project_id)?;
    history.forget(project_id);
    Ok(())
}
