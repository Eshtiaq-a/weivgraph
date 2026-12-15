//! Native macOS screen capture (`screencapture`) and image save dialog (`export_save_image`).

use std::path::Path;

use base64::Engine;
use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::db::ids::check_uuid;
use crate::db::model::IngestionResult;
use crate::db::repo::{projects, sources};
use crate::error::AppError;
use crate::limits::{self, char_len};
use crate::state::AppState;

use super::parse::parse;
use super::{lock_workspace, run_blocking};

const MAX_EXPORT_IMAGE_BYTES: usize = 50 * 1024 * 1024;
const SCREEN_RECORDING_MESSAGE: &str = "Screen capture failed. Grant Screen Recording permission to WeivGraph in System Settings → Privacy & Security → Screen Recording.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Region,
    Window,
    Screen,
}

impl CaptureMode {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "region" => Ok(Self::Region),
            "window" => Ok(Self::Window),
            "screen" => Ok(Self::Screen),
            _ => Err(AppError::validation(
                "mode must be region, window, or screen",
            )),
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn screencapture_flag(self) -> &'static str {
        match self {
            Self::Region => "-i",
            Self::Window => "-iWo",
            Self::Screen => "-x",
        }
    }
}

pub trait ScreenCaptureRunner: Send + Sync {
    /// Spawn screen capture to `destination` and return the process exit status code.
    fn capture(&self, mode: CaptureMode, destination: &Path) -> Result<i32, AppError>;
}

pub struct SystemScreenCaptureRunner;

impl ScreenCaptureRunner for SystemScreenCaptureRunner {
    #[cfg(target_os = "macos")]
    fn capture(&self, mode: CaptureMode, destination: &Path) -> Result<i32, AppError> {
        let status = std::process::Command::new("/usr/sbin/screencapture")
            .arg(mode.screencapture_flag())
            .arg(destination)
            .status()
            .map_err(|err| AppError::io(format!("failed to invoke screencapture: {err}")))?;
        Ok(status.code().unwrap_or(1))
    }

    #[cfg(target_os = "windows")]
    fn capture(&self, _mode: CaptureMode, destination: &Path) -> Result<i32, AppError> {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object System.Drawing.Bitmap($bounds.Width, $bounds.Height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.Left, $bounds.Top, 0, 0, $bmp.Size)
$bmp.Save($env:WEIVGRAPH_CAPTURE_PATH, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose()
$bmp.Dispose()
"#;
        let status = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("WEIVGRAPH_CAPTURE_PATH", destination)
            .status()
            .map_err(|err| AppError::io(format!("failed to capture screen on Windows: {err}")))?;
        Ok(status.code().unwrap_or(1))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn capture(&self, _mode: CaptureMode, _destination: &Path) -> Result<i32, AppError> {
        Err(AppError::unsupported(
            "Screen capture is only supported on macOS and Windows",
        ))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CaptureScreenshotRequest {
    project_id: String,
    mode: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureScreenshotResult {
    pub cancelled: bool,
    pub result: Option<IngestionResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportSaveImageRequest {
    suggested_name: String,
    format: String,
    data_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSaveImageResult {
    pub saved: bool,
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClipboardReadRequest {
    project_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardInputResult {
    pub kind: String,
    pub result: Option<IngestionResult>,
    pub text: Option<String>,
}

pub enum RawClipboard {
    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    PngBytes(Vec<u8>),
    #[cfg(any(test, target_os = "macos", target_os = "windows"))]
    Text(String),
    Empty,
}

pub trait ClipboardReader: Send + Sync {
    fn read(&self, temp_dir: &Path) -> Result<RawClipboard, AppError>;
}

pub struct SystemClipboardReader;

impl ClipboardReader for SystemClipboardReader {
    #[cfg(target_os = "macos")]
    fn read(&self, temp_dir: &Path) -> Result<RawClipboard, AppError> {
        if let Some(png) = read_macos_clipboard_png(temp_dir)? {
            return Ok(RawClipboard::PngBytes(png));
        }
        if let Some(text) = read_macos_clipboard_text()? {
            return Ok(RawClipboard::Text(text));
        }
        Ok(RawClipboard::Empty)
    }

    #[cfg(target_os = "windows")]
    fn read(&self, temp_dir: &Path) -> Result<RawClipboard, AppError> {
        std::fs::create_dir_all(temp_dir)
            .map_err(|err| AppError::io(format!("clipboard temp dir: {err}")))?;
        let png_path = temp_dir.join(format!("clip-{}.png", uuid::Uuid::new_v4()));
        let img_script = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
if ([System.Windows.Forms.Clipboard]::ContainsImage()) {
    $img = [System.Windows.Forms.Clipboard]::GetImage()
    if ($img) {
        $img.Save($env:WEIVGRAPH_CLIP_PNG, [System.Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
    }
}
"#;
        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                img_script,
            ])
            .env("WEIVGRAPH_CLIP_PNG", &png_path)
            .output();
        if let Ok(bytes) = std::fs::read(&png_path) {
            let _ = std::fs::remove_file(&png_path);
            if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                && bytes.len() <= limits::MAX_IMPORT_FILE_BYTES
            {
                return Ok(RawClipboard::PngBytes(bytes));
            }
        }
        let text_script = r#"
Add-Type -AssemblyName System.Windows.Forms
if ([System.Windows.Forms.Clipboard]::ContainsText()) {
    [Console]::Out.Write([System.Windows.Forms.Clipboard]::GetText())
}
"#;
        if let Ok(output) = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                text_script,
            ])
            .output()
        {
            if output.status.success() {
                let raw = String::from_utf8_lossy(&output.stdout);
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    let clipped: String = trimmed
                        .chars()
                        .take(limits::MAX_EXTRACT_CHARS_PER_SOURCE)
                        .collect();
                    return Ok(RawClipboard::Text(clipped));
                }
            }
        }
        Ok(RawClipboard::Empty)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn read(&self, _temp_dir: &Path) -> Result<RawClipboard, AppError> {
        Ok(RawClipboard::Empty)
    }
}

#[cfg(target_os = "macos")]
fn read_macos_clipboard_png(temp_dir: &Path) -> Result<Option<Vec<u8>>, AppError> {
    std::fs::create_dir_all(temp_dir)
        .map_err(|err| AppError::io(format!("clipboard temp dir: {err}")))?;
    let png_path = temp_dir.join(format!("clip-{}.png", uuid::Uuid::new_v4()));
    let png_str = png_path
        .to_str()
        .ok_or_else(|| AppError::io("clipboard temp path not UTF-8"))?;

    let png_script = format!(
        "try\n\
         set imgData to the clipboard as «class PNGf»\n\
         set outFile to open for access POSIX file \"{png_str}\" with write permission\n\
         set eof outFile to 0\n\
         write imgData to outFile\n\
         close access outFile\n\
         return \"ok\"\n\
         on error\n\
         return \"none\"\n\
         end try"
    );
    let _ = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&png_script)
        .output();

    if let Ok(bytes) = std::fs::read(&png_path) {
        let _ = std::fs::remove_file(&png_path);
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= limits::MAX_IMPORT_FILE_BYTES {
            return Ok(Some(bytes));
        }
    }

    // Fallback: some macOS apps copy TIFF images; convert via sips to PNG.
    let tiff_path = temp_dir.join(format!("clip-{}.tiff", uuid::Uuid::new_v4()));
    let tiff_str = tiff_path
        .to_str()
        .ok_or_else(|| AppError::io("clipboard tiff path not UTF-8"))?;
    let tiff_script = format!(
        "try\n\
         set imgData to the clipboard as TIFF picture\n\
         set outFile to open for access POSIX file \"{tiff_str}\" with write permission\n\
         set eof outFile to 0\n\
         write imgData to outFile\n\
         close access outFile\n\
         return \"ok\"\n\
         on error\n\
         return \"none\"\n\
         end try"
    );
    let _ = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&tiff_script)
        .output();

    if tiff_path.is_file() {
        let converted = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", tiff_str, "--out", png_str])
            .output();
        let _ = std::fs::remove_file(&tiff_path);
        if converted.map(|o| o.status.success()).unwrap_or(false) {
            if let Ok(bytes) = std::fs::read(&png_path) {
                let _ = std::fs::remove_file(&png_path);
                if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                    && bytes.len() <= limits::MAX_IMPORT_FILE_BYTES
                {
                    return Ok(Some(bytes));
                }
            }
        }
        let _ = std::fs::remove_file(&png_path);
    }

    Ok(None)
}

#[cfg(target_os = "macos")]
fn read_macos_clipboard_text() -> Result<Option<String>, AppError> {
    let output = std::process::Command::new("/usr/bin/pbpaste")
        .env("LANG", "en_US.UTF-8")
        .output()
        .map_err(|err| AppError::io(format!("failed to invoke pbpaste: {err}")))?;
    if !output.status.success() {
        return Ok(None);
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let clipped: String = trimmed
        .chars()
        .take(limits::MAX_EXTRACT_CHARS_PER_SOURCE)
        .collect();
    Ok(Some(clipped))
}

#[tauri::command]
pub async fn capture_screenshot(
    state: State<'_, AppState>,
    request: Value,
) -> Result<CaptureScreenshotResult, String> {
    let state = state.inner().clone();
    run_blocking(move || capture_with_runner(&state, request, &SystemScreenCaptureRunner)).await
}

pub(crate) fn capture_with_runner(
    state: &AppState,
    request: Value,
    runner: &dyn ScreenCaptureRunner,
) -> Result<CaptureScreenshotResult, AppError> {
    let raw: CaptureScreenshotRequest = parse(request)?;
    check_uuid(&raw.project_id, "projectId")?;
    let mode = CaptureMode::parse(&raw.mode)?;

    {
        let workspace = lock_workspace(state);
        let _project = projects::get(workspace.connection(), &raw.project_id)?;
        let count = sources::count_for_project(workspace.connection(), &raw.project_id)?;
        if count >= limits::MAX_SOURCES_PER_PROJECT as i64 {
            return Err(AppError::validation("project has too many sources"));
        }
    }

    let captures_dir = state.app_data_dir().join("captures");
    std::fs::create_dir_all(&captures_dir)
        .map_err(|err| AppError::io(format!("create captures directory: {err}")))?;
    let dest = captures_dir.join(format!("{}.png", uuid::Uuid::new_v4()));

    let exit_code = runner.capture(mode, &dest)?;
    let has_non_empty_file = dest
        .metadata()
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false);

    if !has_non_empty_file {
        let _ = std::fs::remove_file(&dest);
        if exit_code == 0 {
            return Ok(CaptureScreenshotResult {
                cancelled: true,
                result: None,
            });
        }
        return Err(AppError::unauthorized(SCREEN_RECORDING_MESSAGE));
    }

    let dest_str = dest
        .to_str()
        .ok_or_else(|| AppError::io("capture destination path is not valid UTF-8"))?
        .to_string();

    let mut workspace = lock_workspace(state);
    let mut imported = sources::import_paths(
        workspace.connection_mut(),
        &raw.project_id,
        std::slice::from_ref(&dest_str),
    )?;
    let mut result = imported
        .pop()
        .ok_or_else(|| AppError::invariant("capture import produced no result"))?;

    if let Some(err) = result.error.take() {
        let _ = sources::delete(workspace.connection(), &result.source.id);
        let _ = std::fs::remove_file(&dest);
        return Err(err);
    }

    let title = friendly_screenshot_title();
    if let Ok(updated) = sources::rename_title(workspace.connection(), &result.source.id, &title) {
        result.source = updated;
    }

    Ok(CaptureScreenshotResult {
        cancelled: false,
        result: Some(result),
    })
}

fn friendly_screenshot_title() -> String {
    let now = Local::now();
    format!(
        "Screenshot {:04}-{:02}-{:02} {:02}:{:02}",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute()
    )
}

#[cfg(any(test, target_os = "macos", target_os = "windows"))]
fn friendly_clipboard_title() -> String {
    let now = Local::now();
    format!(
        "Clipboard Image {:04}-{:02}-{:02} {:02}:{:02}",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute()
    )
}

#[tauri::command]
pub async fn clipboard_read_input(
    state: State<'_, AppState>,
    request: Value,
) -> Result<ClipboardInputResult, String> {
    let state = state.inner().clone();
    run_blocking(move || clipboard_read_with_reader(&state, request, &SystemClipboardReader)).await
}

pub(crate) fn clipboard_read_with_reader(
    state: &AppState,
    request: Value,
    reader: &dyn ClipboardReader,
) -> Result<ClipboardInputResult, AppError> {
    let raw: ClipboardReadRequest = parse(request)?;
    check_uuid(&raw.project_id, "projectId")?;

    {
        let workspace = lock_workspace(state);
        let _project = projects::get(workspace.connection(), &raw.project_id)?;
    }

    let imports_dir = state.app_data_dir().join("imports");
    match reader.read(&imports_dir)? {
        #[cfg(any(test, target_os = "macos", target_os = "windows"))]
        RawClipboard::PngBytes(bytes) => {
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(AppError::validation("clipboard image is not valid PNG"));
            }
            if bytes.len() > limits::MAX_IMPORT_FILE_BYTES {
                return Err(AppError::validation("clipboard image exceeds 20MB limit"));
            }
            std::fs::create_dir_all(&imports_dir)
                .map_err(|err| AppError::io(format!("create imports directory: {err}")))?;
            let dest = imports_dir.join(format!("clipboard-{}.png", uuid::Uuid::new_v4()));
            std::fs::write(&dest, &bytes)
                .map_err(|err| AppError::io(format!("write clipboard image: {err}")))?;
            let dest_str = dest
                .to_str()
                .ok_or_else(|| AppError::io("clipboard destination path is not valid UTF-8"))?
                .to_string();

            let mut workspace = lock_workspace(state);
            let mut imported = sources::import_paths(
                workspace.connection_mut(),
                &raw.project_id,
                std::slice::from_ref(&dest_str),
            )?;
            let mut result = imported
                .pop()
                .ok_or_else(|| AppError::invariant("clipboard import produced no result"))?;
            if let Some(err) = result.error.take() {
                let _ = sources::delete(workspace.connection(), &result.source.id);
                let _ = std::fs::remove_file(&dest);
                return Err(err);
            }
            let title = friendly_clipboard_title();
            if let Ok(updated) =
                sources::rename_title(workspace.connection(), &result.source.id, &title)
            {
                result.source = updated;
            }
            Ok(ClipboardInputResult {
                kind: "image".to_string(),
                result: Some(result),
                text: None,
            })
        }
        #[cfg(any(test, target_os = "macos", target_os = "windows"))]
        RawClipboard::Text(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(ClipboardInputResult {
                    kind: "empty".to_string(),
                    result: None,
                    text: None,
                })
            } else {
                let clipped: String = trimmed
                    .chars()
                    .take(limits::MAX_EXTRACT_CHARS_PER_SOURCE)
                    .collect();
                Ok(ClipboardInputResult {
                    kind: "text".to_string(),
                    result: None,
                    text: Some(clipped),
                })
            }
        }
        RawClipboard::Empty => Ok(ClipboardInputResult {
            kind: "empty".to_string(),
            result: None,
            text: None,
        }),
    }
}

#[tauri::command]
pub async fn export_save_image(
    app: AppHandle,
    request: Value,
) -> Result<ExportSaveImageResult, String> {
    run_blocking(move || {
        let (file_name, format, bytes) = validate_export_request(request)?;
        let filter_label = if format == "png" {
            "PNG Image"
        } else {
            "SVG Vector Image"
        };
        let chosen = app
            .dialog()
            .file()
            .set_file_name(&file_name)
            .add_filter(filter_label, &[format.as_str()])
            .blocking_save_file();
        let Some(chosen) = chosen else {
            return Ok(ExportSaveImageResult {
                saved: false,
                path: None,
            });
        };
        let path = chosen
            .into_path()
            .map_err(|err| AppError::io(format!("invalid destination path: {err}")))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| AppError::io(format!("create export directory: {err}")))?;
            }
        }
        std::fs::write(&path, &bytes)
            .map_err(|err| AppError::io(format!("write exported image: {err}")))?;
        Ok(ExportSaveImageResult {
            saved: true,
            path: Some(path.to_string_lossy().into_owned()),
        })
    })
    .await
}

fn validate_export_request(request: Value) -> Result<(String, String, Vec<u8>), AppError> {
    let raw: ExportSaveImageRequest = parse(request)?;
    let trimmed_name = raw.suggested_name.trim();
    let name_len = char_len(trimmed_name);
    if !(1..=255).contains(&name_len) {
        return Err(AppError::validation(
            "suggestedName must be 1 to 255 characters",
        ));
    }
    let format = match raw.format.as_str() {
        "png" => "png".to_string(),
        "svg" => "svg".to_string(),
        _ => return Err(AppError::validation("format must be png or svg")),
    };
    let clean_base = sanitize_export_filename(trimmed_name, &format);
    let encoded = raw.data_base64.trim();
    if encoded.is_empty() {
        return Err(AppError::validation("dataBase64 must not be empty"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| AppError::validation("dataBase64 is not valid base64"))?;
    if bytes.is_empty() {
        return Err(AppError::validation("image data is empty"));
    }
    if bytes.len() > MAX_EXPORT_IMAGE_BYTES {
        return Err(AppError::validation(format!(
            "image data exceeds {} bytes",
            MAX_EXPORT_IMAGE_BYTES
        )));
    }
    Ok((clean_base, format, bytes))
}

fn sanitize_export_filename(name: &str, ext: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("weivgraph-export");
    let cleaned: String = base
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let stem = if trimmed.is_empty() {
        "weivgraph-export".to_string()
    } else {
        trimmed.to_string()
    };
    let suffix = format!(".{ext}");
    if stem.to_ascii_lowercase().ends_with(&suffix) {
        stem
    } else {
        format!("{stem}{suffix}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Workspace;
    use crate::error::AppErrorCode;

    struct MockCaptureRunner {
        exit_code: i32,
        payload: Option<Vec<u8>>,
    }

    impl ScreenCaptureRunner for MockCaptureRunner {
        fn capture(&self, _mode: CaptureMode, destination: &Path) -> Result<i32, AppError> {
            if let Some(bytes) = &self.payload {
                std::fs::write(destination, bytes).unwrap();
            }
            Ok(self.exit_code)
        }
    }

    fn test_state() -> (AppState, String, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("weivgraph-cap-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let workspace = Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Capture Test").unwrap();
        let state = AppState::new(workspace, dir.clone());
        (state, project.id, dir)
    }

    #[test]
    fn capture_returns_cancelled_when_exit_zero_and_no_file() {
        let (state, project_id, dir) = test_state();
        let runner = MockCaptureRunner {
            exit_code: 0,
            payload: None,
        };
        let outcome = capture_with_runner(
            &state,
            serde_json::json!({ "projectId": project_id, "mode": "region" }),
            &runner,
        )
        .unwrap();
        assert!(outcome.cancelled);
        assert!(outcome.result.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn capture_returns_unauthorized_when_nonzero_exit_and_no_file() {
        let (state, project_id, dir) = test_state();
        let runner = MockCaptureRunner {
            exit_code: 1,
            payload: None,
        };
        let err = capture_with_runner(
            &state,
            serde_json::json!({ "projectId": project_id, "mode": "window" }),
            &runner,
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Unauthorized);
        assert!(err.message.contains("Screen Recording"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn capture_imports_ready_png_with_friendly_title() {
        let (state, project_id, dir) = test_state();
        let runner = MockCaptureRunner {
            exit_code: 0,
            payload: Some(b"\x89PNG\r\n\x1a\ncaptured-image-bytes".to_vec()),
        };
        let outcome = capture_with_runner(
            &state,
            serde_json::json!({ "projectId": project_id, "mode": "screen" }),
            &runner,
        )
        .unwrap();
        assert!(!outcome.cancelled);
        let result = outcome.result.expect("ingestion result");
        assert_eq!(result.source.kind, "image");
        assert_eq!(result.source.extract_status, "ready");
        assert!(result.source.title.starts_with("Screenshot "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_export_request_checks_format_and_base64() {
        let encoded = base64::engine::general_purpose::STANDARD.encode(b"<svg></svg>");
        let (name, fmt, bytes) = validate_export_request(serde_json::json!({
            "suggestedName": "Knowledge Map",
            "format": "svg",
            "dataBase64": encoded,
        }))
        .unwrap();
        assert_eq!(name, "Knowledge Map.svg");
        assert_eq!(fmt, "svg");
        assert_eq!(bytes, b"<svg></svg>");

        let bad = validate_export_request(serde_json::json!({
            "suggestedName": "Map",
            "format": "gif",
            "dataBase64": "AAAA",
        }))
        .unwrap_err();
        assert_eq!(bad.code, AppErrorCode::Validation);
    }

    struct MockClipboard(fn() -> RawClipboard);

    impl ClipboardReader for MockClipboard {
        fn read(&self, _temp_dir: &Path) -> Result<RawClipboard, AppError> {
            Ok((self.0)())
        }
    }

    #[test]
    fn clipboard_read_imports_image_or_returns_text_or_empty() {
        let (state, project_id, dir) = test_state();

        let img_res = clipboard_read_with_reader(
            &state,
            serde_json::json!({ "projectId": project_id }),
            &MockClipboard(|| RawClipboard::PngBytes(b"\x89PNG\r\n\x1a\nclip-bytes".to_vec())),
        )
        .unwrap();
        assert_eq!(img_res.kind, "image");
        let imported = img_res.result.expect("imported image");
        assert_eq!(imported.source.kind, "image");
        assert!(imported.source.title.starts_with("Clipboard Image "));

        let txt_res = clipboard_read_with_reader(
            &state,
            serde_json::json!({ "projectId": project_id }),
            &MockClipboard(|| RawClipboard::Text("  Neural circuits fire together.  ".to_string())),
        )
        .unwrap();
        assert_eq!(txt_res.kind, "text");
        assert_eq!(
            txt_res.text.as_deref(),
            Some("Neural circuits fire together.")
        );

        let empty_res = clipboard_read_with_reader(
            &state,
            serde_json::json!({ "projectId": project_id }),
            &MockClipboard(|| RawClipboard::Empty),
        )
        .unwrap();
        assert_eq!(empty_res.kind, "empty");
        assert!(empty_res.result.is_none());
        assert!(empty_res.text.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
