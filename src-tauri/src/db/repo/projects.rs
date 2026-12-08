use rusqlite::{params, Connection, OptionalExtension};

use crate::db::ids::{check_uuid, new_id};
use crate::db::model::{Project, ProjectSummary};
use crate::db::time::now_timestamp;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::super::map_db;

const PROJECT_COLUMNS: &str =
    "id, name, created_at, updated_at, schema_version, default_view, revision";

pub fn create(conn: &Connection, name: &str) -> Result<Project, AppError> {
    let name = normalize_name(name)?;
    let now = now_timestamp();
    let project = Project {
        id: new_id(),
        name,
        created_at: now.clone(),
        updated_at: now,
        schema_version: limits::GRAPH_SCHEMA_VERSION,
        default_view: limits::DEFAULT_VIEW.to_string(),
        revision: 0,
    };
    conn.execute(
        "INSERT INTO projects (id, name, created_at, updated_at, schema_version, default_view, revision)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            project.id,
            project.name,
            project.created_at,
            project.updated_at,
            project.schema_version,
            project.default_view,
            project.revision
        ],
    )
    .map_err(map_db)?;
    Ok(project)
}

pub fn get(conn: &Connection, id: &str) -> Result<Project, AppError> {
    check_uuid(id, "projectId")?;
    let project = conn
        .query_row(
            &format!("SELECT {PROJECT_COLUMNS} FROM projects WHERE id = ?1"),
            [id],
            map_project,
        )
        .optional()
        .map_err(map_db)?
        .ok_or_else(|| AppError::not_found("project not found"))?;
    if project.schema_version != limits::GRAPH_SCHEMA_VERSION {
        return Err(AppError::unsupported("unsupported project schema version"));
    }
    Ok(project)
}

pub fn list(conn: &Connection) -> Result<Vec<ProjectSummary>, AppError> {
    let mut statement = conn
        .prepare(
            "SELECT p.id, p.name, p.updated_at, p.default_view,
                    (SELECT COUNT(*) FROM concept_nodes n WHERE n.project_id = p.id),
                    (SELECT COUNT(*) FROM relation_edges e WHERE e.project_id = p.id)
             FROM projects p
             ORDER BY p.updated_at DESC, p.id ASC",
        )
        .map_err(map_db)?;
    let rows = statement
        .query_map([], |row| {
            Ok(ProjectSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                updated_at: row.get(2)?,
                default_view: row.get(3)?,
                node_count: row.get(4)?,
                edge_count: row.get(5)?,
            })
        })
        .map_err(map_db)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_db)
}

pub fn rename(conn: &Connection, id: &str, name: &str) -> Result<Project, AppError> {
    let name = normalize_name(name)?;
    let _existing = get(conn, id)?;
    let now = now_timestamp();
    conn.execute(
        "UPDATE projects SET name = ?1, updated_at = ?2 WHERE id = ?3",
        params![name, now, id],
    )
    .map_err(map_db)?;
    get(conn, id)
}

pub fn set_default_view(conn: &Connection, id: &str, view_mode: &str) -> Result<Project, AppError> {
    if !limits::VIEW_MODES.contains(&view_mode) {
        return Err(AppError::validation("unknown view mode"));
    }
    let _existing = get(conn, id)?;
    let now = now_timestamp();
    conn.execute(
        "UPDATE projects SET default_view = ?1, updated_at = ?2 WHERE id = ?3",
        params![view_mode, now, id],
    )
    .map_err(map_db)?;
    get(conn, id)
}

/// Graph writes bump `revision`. Rename and the default view do not.
pub fn set_revision(
    conn: &Connection,
    id: &str,
    revision: i64,
    updated_at: &str,
) -> Result<(), AppError> {
    if revision < 0 {
        return Err(AppError::invariant("revision must be >= 0"));
    }
    let updated = conn
        .execute(
            "UPDATE projects SET revision = ?1, updated_at = ?2 WHERE id = ?3",
            params![revision, updated_at, id],
        )
        .map_err(map_db)?;
    if updated == 0 {
        return Err(AppError::not_found("project not found"));
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    let _existing = get(conn, id)?;
    conn.execute("DELETE FROM projects WHERE id = ?1", [id])
        .map_err(map_db)?;
    Ok(())
}

pub fn normalize_name(name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    let len = char_len(trimmed);
    if !(1..=limits::PROJECT_NAME_MAX).contains(&len) {
        return Err(AppError::validation("name must be 1 to 200 characters"));
    }
    Ok(trimmed.to_string())
}

fn map_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: row.get(2)?,
        updated_at: row.get(3)?,
        schema_version: row.get(4)?,
        default_view: row.get(5)?,
        revision: row.get(6)?,
    })
}
