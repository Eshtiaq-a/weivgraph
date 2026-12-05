use rusqlite::{params, Connection};

use crate::db::model::LayoutPosition;
use crate::error::AppError;

use super::super::map_db;

pub fn list_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<LayoutPosition>, AppError> {
    let mut statement = conn
        .prepare(
            "SELECT l.node_id, l.view_mode, l.x, l.y, l.width, l.height
             FROM layouts l
             INNER JOIN concept_nodes n ON n.id = l.node_id
             WHERE n.project_id = ?1
             ORDER BY l.node_id ASC, l.view_mode ASC",
        )
        .map_err(map_db)?;
    let rows = statement
        .query_map([project_id], |row| {
            Ok(LayoutPosition {
                node_id: row.get(0)?,
                view_mode: row.get(1)?,
                x: row.get(2)?,
                y: row.get(3)?,
                width: row.get(4)?,
                height: row.get(5)?,
            })
        })
        .map_err(map_db)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_db)
}

pub fn insert(conn: &Connection, layout: &LayoutPosition) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO layouts (node_id, view_mode, x, y, width, height)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            layout.node_id,
            layout.view_mode,
            layout.x,
            layout.y,
            layout.width,
            layout.height
        ],
    )
    .map_err(map_db)?;
    Ok(())
}
