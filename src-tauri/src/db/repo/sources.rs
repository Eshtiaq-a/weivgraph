use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::ids::{check_uuid, new_id};
use crate::db::model::{ExtractBlock, ExtractedContent, IngestionResult, Source};
use crate::db::time::{now_timestamp, parse_timestamp};
use crate::error::AppError;
use crate::extract::{extract_document, extract_pdf, read_classified, ClassifiedFile, ImportType};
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

/// Import absolute paths. File failures are stored as failed sources.
/// This does not call the AI provider and does not write a graph proposal.
pub fn import_paths(
    conn: &mut Connection,
    project_id: &str,
    paths: &[String],
) -> Result<Vec<IngestionResult>, AppError> {
    check_uuid(project_id, "projectId")?;
    if paths.is_empty() || paths.len() > limits::MAX_IMPORT_FILES {
        return Err(AppError::validation(format!(
            "import accepts 1 to {} paths",
            limits::MAX_IMPORT_FILES
        )));
    }
    let _project = projects::get(conn, project_id)?;
    let count = count_for_project(conn, project_id)?;
    if count.saturating_add(paths.len() as i64) > limits::MAX_SOURCES_PER_PROJECT as i64 {
        return Err(AppError::validation("project has too many sources"));
    }
    let mut results = Vec::with_capacity(paths.len());
    for path in paths {
        results.push(import_one(conn, project_id, path)?);
    }
    Ok(results)
}

fn import_one(
    conn: &mut Connection,
    project_id: &str,
    path: &str,
) -> Result<IngestionResult, AppError> {
    match read_classified(path) {
        Ok(file) => store_classified(conn, project_id, file),
        Err(err) => store_failed(conn, project_id, path, err),
    }
}

fn store_classified(
    conn: &mut Connection,
    project_id: &str,
    file: ClassifiedFile,
) -> Result<IngestionResult, AppError> {
    let extracted = match file.import_type {
        ImportType::PlainText | ImportType::Markdown => {
            extract_document(file.import_type, &file.bytes)
        }
        ImportType::Pdf => extract_pdf(&file.bytes),
        ImportType::Png | ImportType::Jpeg | ImportType::Webp => {
            return insert_result(
                conn,
                project_id,
                &file.title,
                file.import_type.source_kind(),
                Some(file.raw_uri),
                Some(file.checksum),
                "ready",
                None,
                None,
            );
        }
    };
    match extracted {
        Ok((text, blocks)) => insert_result(
            conn,
            project_id,
            &file.title,
            file.import_type.source_kind(),
            Some(file.raw_uri),
            Some(file.checksum),
            "ready",
            None,
            Some((text, blocks)),
        ),
        Err(err) => {
            let err = clip_error(err);
            insert_result(
                conn,
                project_id,
                &file.title,
                file.import_type.source_kind(),
                Some(file.raw_uri),
                Some(file.checksum),
                "failed",
                Some(err.message.clone()),
                None,
            )
            .map(|mut result| {
                result.error = Some(err);
                result
            })
        }
    }
}

fn store_failed(
    conn: &mut Connection,
    project_id: &str,
    path: &str,
    err: AppError,
) -> Result<IngestionResult, AppError> {
    let err = clip_error(err);
    let raw_uri = if path.is_empty() || char_len(path) > limits::MAX_IMPORT_PATH_CHARS {
        None
    } else {
        Some(path.to_string())
    };
    insert_result(
        conn,
        project_id,
        &title_from_failed_path(path),
        kind_from_path(path),
        raw_uri,
        None,
        "failed",
        Some(err.message.clone()),
        None,
    )
    .map(|mut result| {
        result.error = Some(err);
        result
    })
}

#[allow(clippy::too_many_arguments)]
fn insert_result(
    conn: &mut Connection,
    project_id: &str,
    title: &str,
    kind: &str,
    raw_uri: Option<String>,
    checksum: Option<String>,
    status: &str,
    extract_error: Option<String>,
    extract: Option<(String, Vec<ExtractBlock>)>,
) -> Result<IngestionResult, AppError> {
    let title = normalize_title(title).unwrap_or_else(|_| "Import".to_string());
    let now = now_timestamp();
    let source = Source {
        id: new_id(),
        project_id: project_id.to_string(),
        kind: kind.to_string(),
        title,
        created_at: now.clone(),
        updated_at: now.clone(),
        raw_uri,
        checksum,
        extract_status: status.to_string(),
        extract_error,
    };
    let tx = conn.transaction().map_err(map_db)?;
    insert_source(&tx, &source)?;
    let extract = if let Some((text, blocks)) = extract {
        let content = ExtractedContent {
            id: new_id(),
            source_id: source.id.clone(),
            text,
            blocks,
            extracted_at: now,
        };
        extracts::insert(&tx, &content)?;
        Some(content)
    } else {
        None
    };
    tx.commit().map_err(map_db)?;
    Ok(IngestionResult {
        source,
        extract,
        error: None,
    })
}

fn kind_from_path(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "pdf",
        "png" | "jpg" | "jpeg" | "webp" => "image",
        _ => "note",
    }
}

fn title_from_failed_path(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .trim();
    if stem.is_empty() {
        "Import".to_string()
    } else {
        stem.chars().take(limits::NOTE_TITLE_MAX).collect()
    }
}

fn clip_error(err: AppError) -> AppError {
    const MAX: usize = 2_000;
    if char_len(&err.message) <= MAX {
        err
    } else {
        AppError::new(err.code, err.message.chars().take(MAX).collect::<String>())
    }
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    let _existing = get(conn, id)?;
    conn.execute("DELETE FROM sources WHERE id = ?1", [id])
        .map_err(map_db)?;
    Ok(())
}

pub fn rename_title(conn: &Connection, id: &str, title: &str) -> Result<Source, AppError> {
    let title = normalize_title(title)?;
    let _existing = get(conn, id)?;
    let now = now_timestamp();
    conn.execute(
        "UPDATE sources SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![title, now, id],
    )
    .map_err(map_db)?;
    get(conn, id)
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

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use super::*;
    use crate::db::repo::projects;
    use crate::db::Workspace;
    use crate::error::AppErrorCode;
    use crate::extract::sample_pdf;

    fn write_file(dir: &std::path::Path, name: &str, bytes: &[u8]) -> String {
        let path = dir.join(name);
        let mut file = File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn import_stores_text_markdown_pdf_and_image_without_a_proposal() {
        let mut workspace = Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Atlas").unwrap();
        let dir = std::env::temp_dir().join(format!("weivgraph-src-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let note = write_file(&dir, "field.txt", b"Water moves downhill.");
        let markdown = write_file(
            &dir,
            "plants.md",
            b"# Plants\n\nChlorophyll captures light.\n",
        );
        let pdf = write_file(&dir, "pages.pdf", &sample_pdf(&["Page one", "Page two"]));
        let image = write_file(&dir, "shot.png", b"\x89PNG\r\n\x1a\nrest");
        let missing = dir.join("missing.txt").to_string_lossy().into_owned();

        let imported = import_paths(
            workspace.connection_mut(),
            &project.id,
            &[
                note,
                markdown,
                pdf,
                image.clone(),
                missing,
                "relative.txt".to_string(),
            ],
        )
        .unwrap();

        assert_eq!(imported.len(), 6);
        assert_eq!(imported[0].source.kind, "note");
        assert_eq!(imported[0].source.extract_status, "ready");
        assert_eq!(
            imported[0].extract.as_ref().unwrap().text,
            "Water moves downhill."
        );
        assert!(imported[0].source.checksum.as_ref().unwrap().len() == 64);
        assert!(imported[0].source.raw_uri.is_some());
        assert!(imported[0].error.is_none());

        let md = &imported[1];
        assert_eq!(md.source.kind, "note");
        assert_eq!(md.extract.as_ref().unwrap().blocks[0].kind, "heading");
        assert_eq!(md.extract.as_ref().unwrap().blocks[0].text, "Plants");

        let pages = &imported[2];
        assert_eq!(pages.source.kind, "pdf");
        let blocks = &pages.extract.as_ref().unwrap().blocks;
        assert_eq!(blocks[0].kind, "page");
        assert_eq!(blocks[0].page, Some(1));
        assert_eq!(blocks[0].text, "Page one");
        assert_eq!(blocks[1].page, Some(2));
        assert_eq!(blocks[1].text, "Page two");

        let shot = &imported[3];
        assert_eq!(shot.source.kind, "image");
        assert_eq!(shot.source.extract_status, "ready");
        assert!(shot.extract.is_none());
        assert!(shot.error.is_none());
        let raw_uri = shot.source.raw_uri.as_deref().unwrap();
        assert!(raw_uri.ends_with("shot.png"));
        assert!(std::path::Path::new(raw_uri).is_absolute());
        assert!(shot.source.checksum.is_some());

        assert_eq!(imported[4].source.extract_status, "failed");
        assert!(imported[4].extract.is_none());
        assert!(imported[4].error.is_some());
        assert_eq!(
            imported[5].error.as_ref().unwrap().code,
            AppErrorCode::Validation
        );

        let listed = list_for_project(workspace.connection(), &project.id).unwrap();
        assert_eq!(listed.len(), 6);
        let runs: i64 = workspace
            .connection()
            .query_row("SELECT COUNT(*) FROM generation_runs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(runs, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_rejects_a_missing_project_and_an_empty_batch() {
        let mut workspace = Workspace::open_in_memory().unwrap();
        let err = import_paths(
            workspace.connection_mut(),
            "11111111-1111-4111-8111-111111111111",
            &["/tmp/note.txt".to_string()],
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::NotFound);
        let err = import_paths(
            workspace.connection_mut(),
            "11111111-1111-4111-8111-111111111111",
            &[],
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);
    }
}
