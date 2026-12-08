use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::db::model::KnowledgeGraph;
use crate::graph::{self, GraphPatch};
use crate::state::AppState;

use super::parse::parse;
use super::{lock_history, lock_workspace, reject};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectIdRequest {
    project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GraphApplyRequest {
    patch: GraphPatch,
}

#[derive(Debug, Serialize)]
pub struct GraphResult {
    pub graph: KnowledgeGraph,
}

#[tauri::command]
pub fn graph_get(state: State<'_, AppState>, request: Value) -> Result<KnowledgeGraph, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    graph::load_graph(workspace.connection(), &request.project_id).map_err(reject)
}

#[tauri::command]
pub fn graph_apply_patch(
    state: State<'_, AppState>,
    request: Value,
) -> Result<GraphResult, String> {
    let request: GraphApplyRequest = parse(request).map_err(reject)?;
    let mut history = lock_history(&state);
    let mut workspace = lock_workspace(&state);
    let graph =
        graph::apply_and_record(&mut workspace, &mut history, request.patch).map_err(reject)?;
    Ok(GraphResult { graph })
}

#[tauri::command]
pub fn graph_undo(state: State<'_, AppState>, request: Value) -> Result<GraphResult, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let mut history = lock_history(&state);
    let mut workspace = lock_workspace(&state);
    let graph = graph::undo(&mut workspace, &mut history, &request.project_id).map_err(reject)?;
    Ok(GraphResult { graph })
}

#[tauri::command]
pub fn graph_redo(state: State<'_, AppState>, request: Value) -> Result<GraphResult, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let mut history = lock_history(&state);
    let mut workspace = lock_workspace(&state);
    let graph = graph::redo(&mut workspace, &mut history, &request.project_id).map_err(reject)?;
    Ok(GraphResult { graph })
}
