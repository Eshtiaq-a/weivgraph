use rusqlite::{params, Connection};

use crate::db::jsonutil::{parse_object, parse_string_array, write_json};
use crate::db::model::RelationEdge;
use crate::error::AppError;

use super::super::map_db;

struct EdgeRow {
    id: String,
    project_id: String,
    source_node_id: String,
    target_node_id: String,
    relation: String,
    label: Option<String>,
    weight: Option<f64>,
    props_json: String,
    source_ids_json: String,
    origin: String,
    created_at: String,
    updated_at: String,
}

pub fn list_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<RelationEdge>, AppError> {
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, source_node_id, target_node_id, relation, label, weight,
                    props_json, source_ids_json, origin, created_at, updated_at
             FROM relation_edges
             WHERE project_id = ?1
             ORDER BY created_at ASC, id ASC",
        )
        .map_err(map_db)?;
    let rows = statement
        .query_map([project_id], |row| {
            Ok(EdgeRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                source_node_id: row.get(2)?,
                target_node_id: row.get(3)?,
                relation: row.get(4)?,
                label: row.get(5)?,
                weight: row.get(6)?,
                props_json: row.get(7)?,
                source_ids_json: row.get(8)?,
                origin: row.get(9)?,
                created_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })
        .map_err(map_db)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_db)?;
    rows.into_iter().map(into_edge).collect()
}

pub fn insert(conn: &Connection, edge: &RelationEdge) -> Result<(), AppError> {
    let props_json = write_json(&edge.props, "props_json")?;
    let source_ids_json = write_json(&edge.source_ids, "source_ids_json")?;
    conn.execute(
        "INSERT INTO relation_edges (
            id, project_id, source_node_id, target_node_id, relation, label, weight,
            props_json, source_ids_json, origin, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            edge.id,
            edge.project_id,
            edge.source_node_id,
            edge.target_node_id,
            edge.relation,
            edge.label,
            edge.weight,
            props_json,
            source_ids_json,
            edge.origin,
            edge.created_at,
            edge.updated_at
        ],
    )
    .map_err(map_db)?;
    Ok(())
}

fn into_edge(row: EdgeRow) -> Result<RelationEdge, AppError> {
    Ok(RelationEdge {
        id: row.id,
        project_id: row.project_id,
        source_node_id: row.source_node_id,
        target_node_id: row.target_node_id,
        relation: row.relation,
        label: row.label,
        weight: row.weight,
        props: parse_object(&row.props_json, "props_json")?,
        source_ids: parse_string_array(&row.source_ids_json, "source_ids_json")?,
        origin: row.origin,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}
