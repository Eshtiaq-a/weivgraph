//! Workspace metadata for the single database file.
//! Projects, graphs, and history share this file. There is no `workspaces` table.

use rusqlite::Connection;

use crate::error::AppError;

use super::super::map_db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceInfo {
    pub schema_version: i64,
    pub project_count: i64,
}

pub fn info(conn: &Connection) -> Result<WorkspaceInfo, AppError> {
    let schema_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(map_db)?;
    let project_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .map_err(map_db)?;
    Ok(WorkspaceInfo {
        schema_version,
        project_count,
    })
}
