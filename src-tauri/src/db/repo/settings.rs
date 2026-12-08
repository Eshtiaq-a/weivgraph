//! Persisted settings.
//! There is no settings table. Theme stays in `localStorage` under `weivgraph.theme`.
//! The only stored setting is `projects.default_view`.

use rusqlite::Connection;

use crate::db::model::Project;
use crate::error::AppError;

use super::projects;

pub fn get_default_view(conn: &Connection, project_id: &str) -> Result<String, AppError> {
    Ok(projects::get(conn, project_id)?.default_view)
}

pub fn set_default_view(
    conn: &Connection,
    project_id: &str,
    view_mode: &str,
) -> Result<Project, AppError> {
    let _current = get_default_view(conn, project_id)?;
    projects::set_default_view(conn, project_id, view_mode)
}
