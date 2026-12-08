use rusqlite::{params, Connection, OptionalExtension};

use crate::db::ids::{check_uuid, new_id};
use crate::db::model::{ExtractBlock, ExtractedContent, IngestionResult, Source};
use crate::db::time::{now_timestamp, parse_timestamp};
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::super::map_db;
use super::extracts;
use super::projects;

pub fn list_for_project(conn: &Connection, project_id: &str) -> Result<Vec<Source>, AppError> {
    let _project = projects::get(conn, project_id)?;
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, kind, title, created_at, updated_at, raw_uri, checksum, extract_status, extract_error
             FROM sources
             WHERE project_id = ?1
             ORDER BY created_at ASC, id ASC",
        )
        .map_err(map_db)?;
    let rows = statement
        .query_map([project_id], map_source)
        .map_err(map_db)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_db)
}

pub fn get(conn: &Connection, id: &str) -> Result<Source, AppError> {
    check_uuid(id, "sourceId")?;
    conn.query_row(
        "SELECT id, project_id, kind, title, created_at, updated_at, raw_uri, checksum, extract_status, extract_error
         FROM sources WHERE id = ?1",
        [id],
        map_source,
    )
    .optional()
    .map_err(map_db)?
    .ok_or_else(|| AppError::not_found("source not found"))
}

pub fn count_for_project(conn: &Connection, project_id: &str) -> Result<i64, AppError> {
    conn.query_row(
        "SELECT COUNT(*) FROM sources WHERE project_id = ?1",
        [project_id],
        |row| row.get(0),
    )
    .map_err(map_db)
}

pub fn create_note(
    conn: &mut Connection,
    project_id: &str,
    title: &str,
    text: &str,
) -> Result<IngestionResult, AppError> {
    let title = normalize_title(title)?;
    if char_len(text) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
        return Err(AppError::validation("note text is too long"));
    }
    let tx = conn.transaction().map_err(map_db)?;
    let _project = projects::get(&tx, project_id)?;
    let count = count_for_project(&tx, project_id)?;
    if count >= limits::MAX_SOURCES_PER_PROJECT as i64 {
        return Err(AppError::validation("project has too many sources"));
    }
    let now = now_timestamp();
    let source = Source {
        id: new_id(),
        project_id: project_id.to_string(),
        kind: "note".to_string(),
        title,
        created_at: now.clone(),
        updated_at: now.clone(),
        raw_uri: None,
        checksum: None,
        extract_status: "ready".to_string(),
        extract_error: None,
    };
    insert_source(&tx, &source)?;
    let blocks = if text.is_empty() {
        Vec::new()
    } else {
        vec![ExtractBlock {
            kind: "paragraph".to_string(),
            text: text.to_string(),
            page: None,
        }]
    };
    let extract = ExtractedContent {
        id: new_id(),
        source_id: source.id.clone(),
        text: text.to_string(),
        blocks,
        extracted_at: now,
    };
    extracts::insert(&tx, &extract)?;
    tx.commit().map_err(map_db)?;
    Ok(IngestionResult {
        source,
        extract: Some(extract),
        error: None,
    })
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    let _existing = get(conn, id)?;
    conn.execute("DELETE FROM sources WHERE id = ?1", [id])
        .map_err(map_db)?;
    Ok(())
}

fn insert_source(conn: &Connection, source: &Source) -> Result<(), AppError> {
    if !limits::SOURCE_KINDS.contains(&source.kind.as_str()) {
        return Err(AppError::validation("unknown source kind"));
    }
    if !limits::EXTRACT_STATUSES.contains(&source.extract_status.as_str()) {
        return Err(AppError::validation("unknown extract status"));
    }
    parse_timestamp(&source.created_at)?;
    parse_timestamp(&source.updated_at)?;
    conn.execute(
        "INSERT INTO sources (
            id, project_id, kind, title, created_at, updated_at, raw_uri, checksum, extract_status, extract_error
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            source.id,
            source.project_id,
            source.kind,
            source.title,
            source.created_at,
            source.updated_at,
            source.raw_uri,
            source.checksum,
            source.extract_status,
            source.extract_error
        ],
    )
    .map_err(map_db)?;
    Ok(())
}

pub fn normalize_title(title: &str) -> Result<String, AppError> {
    let trimmed = title.trim();
    let len = char_len(trimmed);
    if !(1..=limits::NOTE_TITLE_MAX).contains(&len) {
        return Err(AppError::validation("title must be 1 to 200 characters"));
    }
    Ok(trimmed.to_string())
}

fn map_source(row: &rusqlite::Row<'_>) -> rusqlite::Result<Source> {
    Ok(Source {
        id: row.get(0)?,
        project_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        raw_uri: row.get(6)?,
        checksum: row.get(7)?,
        extract_status: row.get(8)?,
        extract_error: row.get(9)?,
    })
}
