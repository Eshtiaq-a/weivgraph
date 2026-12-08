use std::collections::BTreeSet;
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::db::ids::check_uuid;
use crate::db::model::{IngestionResult, Source};
use crate::db::repo::{extracts, projects, sources};
use crate::error::AppError;
use crate::limits::{self, char_len};
use crate::state::AppState;

use super::parse::parse;
use super::projects::Deleted;
use super::{lock_workspace, reject, run_blocking};

const IMPORTABLE_EXTENSIONS: &[&str] =
    &["txt", "md", "markdown", "pdf", "png", "jpg", "jpeg", "webp"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateNoteRequest {
    project_id: String,
    title: String,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectIdRequest {
    project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportRequest {
    project_id: String,
    paths: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportBytesRequest {
    project_id: String,
    file_name: String,
    data_base64: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SourceIdRequest {
    source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePreview {
    pub source_id: String,
    pub image_data_url: Option<String>,
    pub text: Option<String>,
    pub page_count: Option<usize>,
}

#[tauri::command]
pub fn source_create_note(
    state: State<'_, AppState>,
    request: Value,
) -> Result<IngestionResult, String> {
    let request: CreateNoteRequest = parse(request).map_err(reject)?;
    let mut workspace = lock_workspace(&state);
    sources::create_note(
        workspace.connection_mut(),
        &request.project_id,
        &request.title,
        &request.text,
    )
    .map_err(reject)
}

#[tauri::command]
pub fn source_import(
    state: State<'_, AppState>,
    request: Value,
) -> Result<Vec<IngestionResult>, String> {
    let request: ImportRequest = parse(request).map_err(reject)?;
    let mut workspace = lock_workspace(&state);
    sources::import_paths(
        workspace.connection_mut(),
        &request.project_id,
        &request.paths,
    )
    .map_err(reject)
}

#[tauri::command]
pub async fn source_import_bytes(
    state: State<'_, AppState>,
    request: Value,
) -> Result<IngestionResult, String> {
    let state = state.inner().clone();
    run_blocking(move || import_bytes_impl(&state, request)).await
}

pub(crate) fn import_bytes_impl(
    state: &AppState,
    request: Value,
) -> Result<IngestionResult, AppError> {
    let raw: ImportBytesRequest = parse(request)?;
    check_uuid(&raw.project_id, "projectId")?;

    let trimmed_name = raw.file_name.trim();
    let name_len = char_len(trimmed_name);
    if !(1..=255).contains(&name_len) {
        return Err(AppError::validation("fileName must be 1 to 255 characters"));
    }

    let (sanitized_name, clean_stem, ext) = sanitize_import_filename(trimmed_name)?;
    if !IMPORTABLE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(AppError::validation("unsupported import file extension"));
    }

    let encoded = raw.data_base64.trim();
    if encoded.is_empty() {
        return Err(AppError::validation("dataBase64 must not be empty"));
    }
    let max_b64_len = ((limits::MAX_IMPORT_FILE_BYTES * 4) / 3) + 8;
    if encoded.len() > max_b64_len {
        return Err(AppError::validation(format!(
            "import file exceeds {} bytes",
            limits::MAX_IMPORT_FILE_BYTES
        )));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| AppError::validation("dataBase64 is not valid base64"))?;
    if bytes.is_empty() {
        return Err(AppError::validation("imported file is empty"));
    }
    if bytes.len() > limits::MAX_IMPORT_FILE_BYTES {
        return Err(AppError::validation(format!(
            "import file exceeds {} bytes",
            limits::MAX_IMPORT_FILE_BYTES
        )));
    }

    verify_magic_bytes(&ext, &bytes)?;

    {
        let workspace = lock_workspace(state);
        let _project = projects::get(workspace.connection(), &raw.project_id)?;
        let count = sources::count_for_project(workspace.connection(), &raw.project_id)?;
        if count >= limits::MAX_SOURCES_PER_PROJECT as i64 {
            return Err(AppError::validation("project has too many sources"));
        }
    }

    let imports_dir = state.app_data_dir().join("imports");
    std::fs::create_dir_all(&imports_dir)
        .map_err(|err| AppError::io(format!("create imports directory: {err}")))?;
    let dest = imports_dir.join(format!("{}-{sanitized_name}", uuid::Uuid::new_v4()));
    std::fs::write(&dest, &bytes)
        .map_err(|err| AppError::io(format!("write imported bytes: {err}")))?;

    let dest_str = dest
        .to_str()
        .ok_or_else(|| AppError::io("import destination path is not valid UTF-8"))?
        .to_string();

    let mut workspace = lock_workspace(state);
    let mut results = sources::import_paths(
        workspace.connection_mut(),
        &raw.project_id,
        std::slice::from_ref(&dest_str),
    )?;
    let mut result = results
        .pop()
        .ok_or_else(|| AppError::invariant("byte import produced no result"))?;

    if let Some(err) = result.error.take() {
        let _ = sources::delete(workspace.connection(), &result.source.id);
        let _ = std::fs::remove_file(&dest);
        return Err(err);
    }

    if let Ok(updated) =
        sources::rename_title(workspace.connection(), &result.source.id, &clean_stem)
    {
        result.source = updated;
    }

    Ok(result)
}

fn sanitize_import_filename(raw_name: &str) -> Result<(String, String, String), AppError> {
    let file_name = Path::new(raw_name)
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::validation("fileName is invalid"))?;
    let path = Path::new(file_name);
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext.is_empty() {
        return Err(AppError::validation("fileName must include an extension"));
    }
    let raw_stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Import");
    let clean_stem: String = raw_stem
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .chars()
        .take(120)
        .collect();
    let stem = if clean_stem.is_empty() {
        "Import".to_string()
    } else {
        clean_stem
    };
    let sanitized = format!("{stem}.{ext}");
    Ok((sanitized, stem, ext))
}

fn is_binary_media_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF")
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP")
}

fn verify_magic_bytes(ext: &str, bytes: &[u8]) -> Result<(), AppError> {
    let matches = match ext {
        "pdf" => bytes.starts_with(b"%PDF-"),
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        "txt" | "md" | "markdown" => {
            !is_binary_media_magic(bytes) && std::str::from_utf8(bytes).is_ok()
        }
        _ => false,
    };
    if !matches {
        return Err(AppError::validation(
            "file contents do not match the declared extension",
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn source_pick_and_import(
    app: AppHandle,
    state: State<'_, AppState>,
    request: Value,
) -> Result<Vec<IngestionResult>, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let req: ProjectIdRequest = parse(request)?;
        check_uuid(&req.project_id, "projectId")?;
        {
            let workspace = lock_workspace(&state);
            let _project = projects::get(workspace.connection(), &req.project_id)?;
        }
        let picked = app
            .dialog()
            .file()
            .add_filter(
                "Knowledge Sources",
                &["pdf", "png", "jpg", "jpeg", "webp", "txt", "md", "markdown"],
            )
            .blocking_pick_files();
        let Some(picked) = picked else {
            return Ok(Vec::new());
        };
        if picked.is_empty() {
            return Ok(Vec::new());
        }
        let mut paths = Vec::with_capacity(picked.len().min(limits::MAX_IMPORT_FILES));
        for item in picked.into_iter().take(limits::MAX_IMPORT_FILES) {
            let path = item
                .into_path()
                .map_err(|err| AppError::validation(format!("selected path is invalid: {err}")))?;
            paths.push(path.to_string_lossy().into_owned());
        }
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut workspace = lock_workspace(&state);
        sources::import_paths(workspace.connection_mut(), &req.project_id, &paths)
    })
    .await
}

#[tauri::command]
pub fn source_list(state: State<'_, AppState>, request: Value) -> Result<Vec<Source>, String> {
    let request: ProjectIdRequest = parse(request).map_err(reject)?;
    let workspace = lock_workspace(&state);
    sources::list_for_project(workspace.connection(), &request.project_id).map_err(reject)
}

#[tauri::command]
pub async fn source_preview(
    state: State<'_, AppState>,
    request: Value,
) -> Result<SourcePreview, String> {
    let state = state.inner().clone();
    run_blocking(move || preview_source_impl(&state, request)).await
}

pub(crate) fn preview_source_impl(
    state: &AppState,
    request: Value,
) -> Result<SourcePreview, AppError> {
    let req: SourceIdRequest = parse(request)?;
    check_uuid(&req.source_id, "sourceId")?;

    let (source, extract) = {
        let workspace = lock_workspace(state);
        let source = sources::get(workspace.connection(), &req.source_id)?;
        let extract = extracts::get_for_source(workspace.connection(), &req.source_id)?;
        (source, extract)
    };

    if source.kind == "image" {
        let image_data_url = source.raw_uri.as_deref().and_then(read_image_preview_url);
        return Ok(SourcePreview {
            source_id: source.id,
            image_data_url,
            text: None,
            page_count: None,
        });
    }

    let text = extract.as_ref().map(|content| {
        content
            .text
            .chars()
            .take(limits::MAX_PREVIEW_TEXT_CHARS)
            .collect::<String>()
    });

    let page_count = if source.kind == "pdf" {
        extract.as_ref().map(|content| {
            let distinct_pages: BTreeSet<i64> =
                content.blocks.iter().filter_map(|b| b.page).collect();
            if !distinct_pages.is_empty() {
                distinct_pages.len()
            } else {
                content.blocks.iter().filter(|b| b.kind == "page").count()
            }
        })
    } else {
        None
    };

    Ok(SourcePreview {
        source_id: source.id,
        image_data_url: None,
        text,
        page_count,
    })
}

fn read_image_preview_url(raw_uri: &str) -> Option<String> {
    let path = Path::new(raw_uri);
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limits::MAX_PREVIEW_IMAGE_BYTES as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > limits::MAX_PREVIEW_IMAGE_BYTES {
        return None;
    }
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return None;
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

#[tauri::command]
pub fn source_delete(state: State<'_, AppState>, request: Value) -> Result<Deleted, String> {
    let request: SourceIdRequest = parse(request).map_err(reject)?;
    let raw_uri = {
        let workspace = lock_workspace(&state);
        let existing = sources::get(workspace.connection(), &request.source_id).map_err(reject)?;
        sources::delete(workspace.connection(), &request.source_id).map_err(reject)?;
        existing.raw_uri
    };
    if let Some(uri) = raw_uri {
        unlink_managed_source_file(state.app_data_dir(), &uri);
    }
    Ok(Deleted { deleted: true })
}

fn unlink_managed_source_file(app_data_dir: &std::path::Path, raw_uri: &str) {
    let Ok(canonical_file) = std::fs::canonicalize(raw_uri) else {
        return;
    };
    for subdir in ["captures", "imports"] {
        if let Ok(managed_dir) = std::fs::canonicalize(app_data_dir.join(subdir)) {
            if canonical_file.starts_with(&managed_dir) {
                let _ = std::fs::remove_file(&canonical_file);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Workspace;
    use crate::error::AppErrorCode;
    use crate::extract::sample_pdf;

    fn setup() -> (AppState, String, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("weivgraph-bytes-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let workspace = Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Bytes Project").unwrap();
        let state = AppState::new(workspace, dir.clone());
        (state, project.id, dir)
    }

    #[test]
    fn import_bytes_rejects_spoofed_magic_bytes_and_bad_extensions() {
        let (state, project_id, dir) = setup();
        let fake_png = base64::engine::general_purpose::STANDARD.encode(b"not really a png");
        let err = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "clipboard.png",
                "dataBase64": fake_png,
            }),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);
        assert!(err.message.contains("do not match"));

        let fake_pdf = base64::engine::general_purpose::STANDARD.encode(b"hello world");
        let err = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "paper.pdf",
                "dataBase64": fake_pdf,
            }),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);

        let fake_webp = base64::engine::general_purpose::STANDARD.encode(b"RIFF0000NOPE");
        let err = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "photo.webp",
                "dataBase64": fake_webp,
            }),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);

        let png_in_txt =
            base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\nsecret");
        let err = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "sneaky.txt",
                "dataBase64": png_in_txt,
            }),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);

        let bad_ext = base64::engine::general_purpose::STANDARD.encode(b"hello");
        let err = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "script.exe",
                "dataBase64": bad_ext,
            }),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Validation);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_bytes_and_preview_work_for_image_pdf_and_markdown() {
        let (state, project_id, dir) = setup();

        // 1. PNG image
        let png_b64 =
            base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\npixeldata");
        let img = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "../Pasted Image.png",
                "dataBase64": png_b64,
            }),
        )
        .unwrap();
        assert_eq!(img.source.kind, "image");
        assert_eq!(img.source.title, "Pasted Image");
        let img_preview =
            preview_source_impl(&state, serde_json::json!({ "sourceId": img.source.id })).unwrap();
        assert!(img_preview
            .image_data_url
            .as_deref()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(img_preview.text.is_none());

        // 2. PDF with 2 pages
        let pdf_bytes = sample_pdf(&["First page text", "Second page text"]);
        let pdf_b64 = base64::engine::general_purpose::STANDARD.encode(&pdf_bytes);
        let pdf = import_bytes_impl(
            &state,
            serde_json::json!({
                "projectId": project_id,
                "fileName": "slides.pdf",
                "dataBase64": pdf_b64,
            }),
        )
        .unwrap();
        assert_eq!(pdf.source.kind, "pdf");
        assert_eq!(pdf.source.title, "slides");
        let pdf_preview =
            preview_source_impl(&state, serde_json::json!({ "sourceId": pdf.source.id })).unwrap();
        assert_eq!(pdf_preview.page_count, Some(2));
        assert!(pdf_preview.text.unwrap().contains("First page text"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
