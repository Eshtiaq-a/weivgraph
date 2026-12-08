//! AI generation history (`generation_runs`).
//! This repository does not call Gemini. Rows must not contain credential keys.
//! Command wiring for analyze, apply, and discard is a later change.
#![allow(dead_code)]

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::ids::check_uuid;
use crate::db::jsonutil::{contains_credential_key, parse_json_value};
#[cfg(test)]
use crate::db::time::now_timestamp;
use crate::db::time::parse_timestamp;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::super::map_db;
use super::projects;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationRun {
    pub id: String,
    pub project_id: String,
    pub model: String,
    pub status: String,
    pub request_json: String,
    pub proposal_json: Option<String>,
    pub error_json: Option<String>,
    pub created_at: String,
}

pub fn insert(conn: &Connection, run: &GenerationRun) -> Result<(), AppError> {
    check_uuid(&run.id, "proposalId")?;
    let _project = projects::get(conn, &run.project_id)?;
    if run.model.trim().is_empty() || char_len(&run.model) > 200 {
        return Err(AppError::validation("model must be 1 to 200 characters"));
    }
    if !limits::RUN_STATUSES.contains(&run.status.as_str()) {
        return Err(AppError::validation("unknown generation status"));
    }
    parse_timestamp(&run.created_at)?;
    reject_credentials(&run.request_json, "request_json")?;
    if let Some(proposal) = &run.proposal_json {
        reject_credentials(proposal, "proposal_json")?;
    }
    if let Some(error_json) = &run.error_json {
        reject_credentials(error_json, "error_json")?;
    }
    conn.execute(
        "INSERT INTO generation_runs (
            id, project_id, model, status, request_json, proposal_json, error_json, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run.id,
            run.project_id,
            run.model,
            run.status,
            run.request_json,
            run.proposal_json,
            run.error_json,
            run.created_at
        ],
    )
    .map_err(map_db)?;
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> Result<GenerationRun, AppError> {
    check_uuid(id, "proposalId")?;
    conn.query_row(
        "SELECT id, project_id, model, status, request_json, proposal_json, error_json, created_at
         FROM generation_runs WHERE id = ?1",
        [id],
        map_run,
    )
    .optional()
    .map_err(map_db)?
    .ok_or_else(|| AppError::not_found("generation run not found"))
}

pub fn list_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<GenerationRun>, AppError> {
    let _project = projects::get(conn, project_id)?;
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, model, status, request_json, proposal_json, error_json, created_at
             FROM generation_runs
             WHERE project_id = ?1
             ORDER BY created_at ASC, id ASC",
        )
        .map_err(map_db)?;
    let rows = statement.query_map([project_id], map_run).map_err(map_db)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_db)
}

pub fn set_status(conn: &Connection, id: &str, status: &str) -> Result<GenerationRun, AppError> {
    if !limits::RUN_STATUSES.contains(&status) {
        return Err(AppError::validation("unknown generation status"));
    }
    let _existing = get(conn, id)?;
    conn.execute(
        "UPDATE generation_runs SET status = ?1 WHERE id = ?2",
        params![status, id],
    )
    .map_err(map_db)?;
    get(conn, id)
}

#[cfg(test)]
pub fn fresh(project_id: &str, id: &str, request_json: &str) -> GenerationRun {
    GenerationRun {
        id: id.to_string(),
        project_id: project_id.to_string(),
        model: "gemini-2.5-flash".to_string(),
        status: "succeeded".to_string(),
        request_json: request_json.to_string(),
        proposal_json: None,
        error_json: None,
        created_at: now_timestamp(),
    }
}

fn reject_credentials(json: &str, field: &str) -> Result<(), AppError> {
    let value = parse_json_value(json, field)?;
    if contains_credential_key(&value) {
        return Err(AppError::validation(
            "generation history must not include credentials",
        ));
    }
    Ok(())
}

fn map_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<GenerationRun> {
    Ok(GenerationRun {
        id: row.get(0)?,
        project_id: row.get(1)?,
        model: row.get(2)?,
        status: row.get(3)?,
        request_json: row.get(4)?,
        proposal_json: row.get(5)?,
        error_json: row.get(6)?,
        created_at: row.get(7)?,
    })
}
