use rusqlite::{params, Connection};

use crate::db::jsonutil::{parse_object, parse_string_array, write_json};
use crate::db::model::ConceptNode;
use crate::error::AppError;

use super::super::map_db;

struct NodeRow {
    id: String,
    project_id: String,
    label: String,
    summary: Option<String>,
    kind: String,
    props_json: String,
    source_ids_json: String,
    origin: String,
    created_at: String,
    updated_at: String,
}

pub fn list_for_project(conn: &Connection, project_id: &str) -> Result<Vec<ConceptNode>, AppError> {
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, label, summary, kind, props_json, source_ids_json, origin, created_at, updated_at
             FROM concept_nodes
             WHERE project_id = ?1
             ORDER BY created_at ASC, id ASC",
        )
        .map_err(map_db)?;
    let rows = statement
        .query_map([project_id], |row| {
            Ok(NodeRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                label: row.get(2)?,
                summary: row.get(3)?,
                kind: row.get(4)?,
                props_json: row.get(5)?,
                source_ids_json: row.get(6)?,
                origin: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })
        .map_err(map_db)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_db)?;
    rows.into_iter().map(into_node).collect()
}

pub fn insert(conn: &Connection, node: &ConceptNode) -> Result<(), AppError> {
    let props_json = write_json(&node.props, "props_json")?;
    let source_ids_json = write_json(&node.source_ids, "source_ids_json")?;
    conn.execute(
        "INSERT INTO concept_nodes (
            id, project_id, label, summary, kind, props_json, source_ids_json, origin, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            node.id,
            node.project_id,
            node.label,
            node.summary,
            node.kind,
            props_json,
            source_ids_json,
            node.origin,
            node.created_at,
            node.updated_at
        ],
    )
    .map_err(map_db)?;
    Ok(())
}

pub fn delete_for_project(conn: &Connection, project_id: &str) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM concept_nodes WHERE project_id = ?1",
        [project_id],
    )
    .map_err(map_db)?;
    Ok(())
}

fn into_node(row: NodeRow) -> Result<ConceptNode, AppError> {
    Ok(ConceptNode {
        id: row.id,
        project_id: row.project_id,
        label: row.label,
        summary: row.summary,
        kind: row.kind,
        props: parse_object(&row.props_json, "props_json")?,
        source_ids: parse_string_array(&row.source_ids_json, "source_ids_json")?,
        origin: row.origin,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}
