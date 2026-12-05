use rusqlite::Connection;

use crate::db::model::{KnowledgeGraph, ProjectSnapshot};
use crate::db::repo::{edges, layouts, nodes, projects, sources};
use crate::db::time::now_timestamp;
use crate::db::Workspace;
use crate::error::AppError;

use super::history::{GraphSnapshot, History};
use super::patch::{self, GraphPatch};
use super::validate;

pub struct AppliedPatch {
    pub before: GraphSnapshot,
    pub graph: KnowledgeGraph,
}

pub fn load_graph(conn: &Connection, project_id: &str) -> Result<KnowledgeGraph, AppError> {
    let project = projects::get(conn, project_id)?;
    assemble(conn, &project.id, project.revision)
}

pub fn open_project(conn: &Connection, project_id: &str) -> Result<ProjectSnapshot, AppError> {
    let project = projects::get(conn, project_id)?;
    let sources = sources::list_for_project(conn, project_id)?;
    let graph = assemble(conn, &project.id, project.revision)?;
    Ok(ProjectSnapshot {
        project,
        sources,
        graph,
    })
}

pub fn apply_patch(workspace: &mut Workspace, patch: GraphPatch) -> Result<AppliedPatch, AppError> {
    patch::prepare(&patch)?;
    let tx = workspace
        .connection_mut()
        .transaction()
        .map_err(crate::db::map_db)?;
    let project = projects::get(&tx, &patch.project_id)?;
    if project.revision != patch.base_revision {
        return Err(AppError::conflict("stale graph revision"));
    }
    let current = assemble(&tx, &project.id, project.revision)?;
    let before = GraphSnapshot::from_graph(&current);
    let mut next = current;
    let now = now_timestamp();
    patch::apply_ops(&mut next, &patch.ops, &now)?;
    next.revision = project
        .revision
        .checked_add(1)
        .ok_or_else(|| AppError::invariant("revision overflow"))?;
    validate::validate_graph(&next)?;
    save(&tx, &next, &now)?;
    let stored = assemble(&tx, &project.id, next.revision)?;
    tx.commit().map_err(crate::db::map_db)?;
    Ok(AppliedPatch {
        before,
        graph: stored,
    })
}

pub fn apply_and_record(
    workspace: &mut Workspace,
    history: &mut History,
    patch: GraphPatch,
) -> Result<KnowledgeGraph, AppError> {
    let applied = apply_patch(workspace, patch)?;
    history.record_change(&applied.graph.project_id, applied.before);
    Ok(applied.graph)
}

pub fn undo(
    workspace: &mut Workspace,
    history: &mut History,
    project_id: &str,
) -> Result<KnowledgeGraph, AppError> {
    let current = load_graph(workspace.connection(), project_id)?;
    let previous = history.pop_undo(project_id)?;
    match restore(workspace, project_id, &previous) {
        Ok(graph) => {
            history.push_redo(project_id, GraphSnapshot::from_graph(&current));
            Ok(graph)
        }
        Err(err) => {
            history.push_undo(project_id, previous);
            Err(err)
        }
    }
}

pub fn redo(
    workspace: &mut Workspace,
    history: &mut History,
    project_id: &str,
) -> Result<KnowledgeGraph, AppError> {
    let current = load_graph(workspace.connection(), project_id)?;
    let next = history.pop_redo(project_id)?;
    match restore(workspace, project_id, &next) {
        Ok(graph) => {
            history.push_undo(project_id, GraphSnapshot::from_graph(&current));
            Ok(graph)
        }
        Err(err) => {
            history.push_redo(project_id, next);
            Err(err)
        }
    }
}

pub fn restore(
    workspace: &mut Workspace,
    project_id: &str,
    snapshot: &GraphSnapshot,
) -> Result<KnowledgeGraph, AppError> {
    let tx = workspace
        .connection_mut()
        .transaction()
        .map_err(crate::db::map_db)?;
    let project = projects::get(&tx, project_id)?;
    let revision = project
        .revision
        .checked_add(1)
        .ok_or_else(|| AppError::invariant("revision overflow"))?;
    let next = KnowledgeGraph {
        project_id: project.id.clone(),
        revision,
        nodes: snapshot.nodes.clone(),
        edges: snapshot.edges.clone(),
        layouts: snapshot.layouts.clone(),
    };
    validate::validate_graph(&next)?;
    let now = now_timestamp();
    save(&tx, &next, &now)?;
    let stored = assemble(&tx, &project.id, revision)?;
    tx.commit().map_err(crate::db::map_db)?;
    Ok(stored)
}

fn assemble(
    conn: &Connection,
    project_id: &str,
    revision: i64,
) -> Result<KnowledgeGraph, AppError> {
    let graph = KnowledgeGraph {
        project_id: project_id.to_string(),
        revision,
        nodes: nodes::list_for_project(conn, project_id)?,
        edges: edges::list_for_project(conn, project_id)?,
        layouts: layouts::list_for_project(conn, project_id)?,
    };
    validate::validate_graph(&graph)?;
    Ok(graph)
}

fn save(conn: &Connection, graph: &KnowledgeGraph, updated_at: &str) -> Result<(), AppError> {
    nodes::delete_for_project(conn, &graph.project_id)?;
    for node in &graph.nodes {
        nodes::insert(conn, node)?;
    }
    for edge in &graph.edges {
        edges::insert(conn, edge)?;
    }
    for layout in &graph.layouts {
        layouts::insert(conn, layout)?;
    }
    projects::set_revision(conn, &graph.project_id, graph.revision, updated_at)?;
    Ok(())
}
