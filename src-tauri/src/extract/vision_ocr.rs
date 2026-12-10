//! Offline macOS Apple Vision OCR (`VNRecognizeTextRequest`) via JXA.
//! Runs locally on the Apple Silicon Neural Engine / CPU in ~150-300ms with
//! zero model downloads, zero API keys, and zero Xcode dependencies.
//!
//! Layout reconstruction:
//! 1. Filters macOS/slide/browser UI chrome noise (clocks, battery %, lone glyphs, page counters).
//! 2. Merges same-row horizontal text fragments into single visual lines.
//! 3. Reconstructs wrapped multi-line paragraphs and bullets.
//! 4. Detects visual indentation from `x` coordinates to emit nested Markdown bullets.
//! 5. Promotes large top/section text into `#` and `##` Markdown headings.

use std::path::Path;

use serde::Deserialize;

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OcrLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    pub height: f64,
}

#[cfg(target_os = "macos")]
const VISION_OCR_JXA: &str = r#"
ObjC.import("Foundation");
ObjC.import("Vision");
function run(argv) {
  if (!argv || argv.length === 0) return "[]";
  const url = $.NSURL.fileURLWithPath(argv[0]);
  const req = $.VNRecognizeTextRequest.alloc.init;
  req.recognitionLevel = 0;
  req.usesLanguageCorrection = true;
  const handler = $.VNImageRequestHandler.alloc.initWithURLOptions(url, $.NSDictionary.dictionary);
  handler.performRequestsError($.NSArray.arrayWithObject(req), null);
  const out = [];
  const res = req.results;
  if (res) {
    for (let i = 0; i < res.count; i++) {
      const obs = res.objectAtIndex(i);
      const top = obs.topCandidates(1);
      if (top && top.count > 0) {
        const box = obs.boundingBox;
        out.push({
          text: ObjC.unwrap(top.objectAtIndex(0).string),
          x: Number(box.origin.x),
          y: Number(box.origin.y),
          width: Number(box.size.width),
          height: Number(box.size.height)
        });
      }
    }
  }
  return JSON.stringify(out);
}
"#;

/// Extract text lines and normalized bounding boxes from an image using macOS Vision.
#[cfg(target_os = "macos")]
pub fn extract_image_ocr(path: &Path) -> Result<Vec<OcrLine>, AppError> {
    let path_str = path
        .to_str()
        .ok_or_else(|| AppError::io("image path is not valid UTF-8"))?;
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", VISION_OCR_JXA, "--", path_str])
        .output()
        .map_err(|err| AppError::io(format!("failed to invoke Apple Vision OCR: {err}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::io(format!(
            "Apple Vision OCR failed: {}",
            stderr.trim()
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let lines: Vec<OcrLine> = serde_json::from_str(trimmed)
        .map_err(|err| AppError::io(format!("invalid Vision OCR JSON: {err}")))?;
    Ok(lines
        .into_iter()
        .filter(|l| !l.text.trim().is_empty())
        .collect())
}

#[cfg(target_os = "windows")]
const WINDOWS_OCR_PS: &str = r#"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
Function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Ocr.OcrEngine,Windows.Media.Ocr,ContentType=WindowsRuntime] | Out-Null
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:WEIVGRAPH_OCR_PATH)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
$result = Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
$w = [double][Math]::Max($bitmap.PixelWidth, 1)
$h = [double][Math]::Max($bitmap.PixelHeight, 1)
$out = @()
foreach ($line in $result.Lines) {
    if ($line.Words.Count -eq 0) { continue }
    $minX = [double]::PositiveInfinity
    $minY = [double]::PositiveInfinity
    $maxX = 0.0
    $maxY = 0.0
    foreach ($word in $line.Words) {
        $r = $word.BoundingRect
        if ($r.X -lt $minX) { $minX = $r.X }
        if ($r.Y -lt $minY) { $minY = $r.Y }
        if (($r.X + $r.Width) -gt $maxX) { $maxX = $r.X + $r.Width }
        if (($r.Y + $r.Height) -gt $maxY) { $maxY = $r.Y + $r.Height }
    }
    $out += @{
        text = $line.Text
        x = $minX / $w
        y = 1.0 - ($maxY / $h)
        width = ($maxX - $minX) / $w
        height = ($maxY - $minY) / $h
    }
}
ConvertTo-Json -InputObject $out -Compress
"#;

/// Extract text lines and normalized bounding boxes from an image using Windows 10/11 WinRT OCR.
#[cfg(target_os = "windows")]
pub fn extract_image_ocr(path: &Path) -> Result<Vec<OcrLine>, AppError> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            WINDOWS_OCR_PS,
        ])
        .env("WEIVGRAPH_OCR_PATH", &abs)
        .output()
        .map_err(|err| AppError::io(format!("failed to invoke Windows OCR: {err}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::io(format!(
            "Windows OCR failed: {}",
            stderr.trim()
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Vec::new());
    }
    let lines: Vec<OcrLine> = serde_json::from_str(trimmed)
        .map_err(|err| AppError::io(format!("invalid Windows OCR JSON: {err}")))?;
    Ok(lines
        .into_iter()
        .filter(|l| !l.text.trim().is_empty())
        .collect())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn extract_image_ocr(_path: &Path) -> Result<Vec<OcrLine>, AppError> {
    Err(AppError::unsupported(
        "Local offline OCR is available on macOS and Windows",
    ))
}

#[derive(Debug, Clone)]
struct MergedRow {
    text: String,
    x: f64,
    y: f64,
    height: f64,
}

/// Convert bounding-box OCR lines into clean, layout-aware Markdown so the local
/// graph engine preserves slide titles, section headings, nested bullets, and wrapped prose.
pub fn ocr_lines_to_markdown(lines: &[OcrLine], fallback_title: Option<&str>) -> String {
    if lines.is_empty() {
        return fallback_title
            .map(|t| format!("# {}", t.trim()))
            .unwrap_or_default();
    }

    // 1. Compute median height before filtering so we can spot tiny footer/chrome text.
    let mut heights: Vec<f64> = lines
        .iter()
        .map(|l| l.height)
        .filter(|h| h.is_finite() && *h > 0.0)
        .collect();
    heights.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_h = if heights.is_empty() {
        0.04
    } else {
        heights[heights.len() / 2]
    };

    // 2. Filter out UI chrome noise and sort top-to-bottom (Vision y=1 is top, y=0 is bottom).
    let mut cleaned: Vec<&OcrLine> = lines
        .iter()
        .filter(|l| !is_ocr_noise(l, median_h))
        .collect();
    if cleaned.is_empty() {
        return fallback_title
            .map(|t| format!("# {}", t.trim()))
            .unwrap_or_default();
    }
    cleaned.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });

    // 3. Merge horizontal fragments that sit on the same visual row.
    let mut rows: Vec<MergedRow> = Vec::new();
    for line in cleaned {
        let text = line.text.trim();
        let mut merged = false;
        if let Some(prev) = rows.last_mut() {
            let tol = prev.height.min(line.height).max(0.015) * 0.55;
            if (prev.y - line.y).abs() <= tol {
                // Same visual row: keep left-to-right order.
                if line.x >= prev.x {
                    prev.text.push(' ');
                    prev.text.push_str(text);
                } else {
                    prev.text = format!("{text} {}", prev.text);
                    prev.x = line.x;
                }
                prev.height = prev.height.max(line.height);
                merged = true;
            }
        }
        if !merged {
            rows.push(MergedRow {
                text: text.to_string(),
                x: line.x,
                y: line.y,
                height: line.height,
            });
        }
    }

    // Re-filter merged rows in case joined chrome forms a date/time header (e.g. "Wed 9 Dec 12:32 PM").
    rows.retain(|r| !is_chrome_text(&r.text));
    if rows.is_empty() {
        return fallback_title
            .map(|t| format!("# {}", t.trim()))
            .unwrap_or_default();
    }

    // 4. Reconstruct wrapped multi-line bullets & paragraphs.
    let mut logical: Vec<MergedRow> = Vec::new();
    for row in rows {
        let is_bullet = starts_with_bullet(&row.text);
        let is_large = row.height >= median_h * 1.24 && row.text.split_whitespace().count() <= 14;
        let can_merge_prev = if let Some(prev) = logical.last() {
            let prev_is_large =
                prev.height >= median_h * 1.24 && prev.text.split_whitespace().count() <= 14;
            let v_gap = prev.y - row.y;
            let similar_h = row.height >= prev.height * 0.78 && row.height <= prev.height * 1.28;
            let aligned_x = (row.x - prev.x).abs() <= 0.055
                || (starts_with_bullet(&prev.text) && row.x >= prev.x && row.x <= prev.x + 0.08);
            let prev_ends_terminal =
                prev.text.ends_with(['.', '!', '?']) && prev.text.split_whitespace().count() >= 6;
            !is_bullet
                && !is_large
                && !prev_is_large
                && similar_h
                && aligned_x
                && v_gap > 0.0
                && v_gap <= prev.height.max(median_h) * 1.9
                && !prev_ends_terminal
        } else {
            false
        };

        if can_merge_prev {
            if let Some(prev) = logical.last_mut() {
                if prev.text.ends_with('-') && !prev.text.ends_with(" -") {
                    prev.text.pop();
                    prev.text.push_str(&row.text);
                } else {
                    prev.text.push(' ');
                    prev.text.push_str(&row.text);
                }
                prev.y = row.y;
            }
        } else {
            logical.push(row);
        }
    }

    // 5. Compute body base margin for indentation detection.
    let base_x = logical
        .iter()
        .filter(|r| r.height < median_h * 1.24)
        .map(|r| r.x)
        .fold(f64::INFINITY, f64::min);
    let base_x = if base_x.is_finite() { base_x } else { 0.0 };

    // 6. Emit structured Markdown with headings and indentation-preserving bullets.
    let mut md_lines: Vec<String> = Vec::new();
    let mut saw_h1 = false;

    for (idx, row) in logical.iter().enumerate() {
        let text = row.text.trim();
        let word_count = text.split_whitespace().count();
        let is_large = row.height >= median_h * 1.24 && word_count <= 14;
        let is_top_title = !saw_h1 && idx <= 2 && word_count <= 12 && row.height >= median_h * 1.08;

        if !saw_h1 && (is_large || is_top_title) && !starts_with_bullet(text) {
            md_lines.push(format!("# {text}"));
            saw_h1 = true;
        } else if is_large && !starts_with_bullet(text) {
            md_lines.push(format!("## {text}"));
        } else if let Some(body) = strip_bullet_prefix(text) {
            let indent_delta = (row.x - base_x).max(0.0);
            let indent = if indent_delta >= 0.085 {
                "    "
            } else if indent_delta >= 0.035 {
                "  "
            } else {
                ""
            };
            md_lines.push(format!("{indent}- {body}"));
        } else {
            md_lines.push(text.to_string());
        }
    }

    if !saw_h1 {
        if let Some(title) = fallback_title.map(str::trim).filter(|t| !t.is_empty()) {
            md_lines.insert(0, format!("# {title}"));
        }
    }

    md_lines.join("\n")
}

fn starts_with_bullet(text: &str) -> bool {
    strip_bullet_prefix(text).is_some()
}

fn strip_bullet_prefix(text: &str) -> Option<&str> {
    for prefix in ["• ", "- ", "* ", "▪ ", "◦ ", "▸ ", "► ", "– ", "— "] {
        if let Some(rest) = text.strip_prefix(prefix) {
            let t = rest.trim();
            if !t.is_empty() {
                return Some(t);
            }
        }
    }
    let digits = text.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && digits <= 2 {
        let after = &text[digits..];
        if let Some(rest) = after
            .strip_prefix(". ")
            .or_else(|| after.strip_prefix(") "))
        {
            let t = rest.trim();
            if !t.is_empty() {
                return Some(t);
            }
        }
    }
    None
}

fn is_ocr_noise(line: &OcrLine, median_h: f64) -> bool {
    let text = line.text.trim();
    // Skip empty or lone punctuation / icons
    if text.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
        return true;
    }
    // Skip tiny bottom-edge watermarks / slide page numbers
    if line.y < 0.055 && line.height < median_h * 0.65 && text.split_whitespace().count() <= 4 {
        return true;
    }
    is_chrome_text(text)
}

fn is_chrome_text(text: &str) -> bool {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();

    // Slide / page counters like "3 / 15", "Page 4", "12 of 40"
    if trimmed.len() <= 14 {
        let is_counter = trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '/' | '-' | ' ' | '|' | '.'))
            && trimmed.chars().any(|c| c.is_ascii_digit());
        if is_counter {
            return true;
        }
        if (lower.starts_with("page ") || lower.starts_with("slide "))
            && trimmed.chars().any(|c| c.is_ascii_digit())
            && trimmed.split_whitespace().count() <= 4
        {
            return true;
        }
    }

    // Battery percentage or temperature chip ("72%", "25°C")
    if trimmed.len() <= 6
        && (trimmed.ends_with('%') || trimmed.ends_with("°C") || trimmed.ends_with("°F"))
        && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return true;
    }

    // Clock / menu bar timestamp ("12:32 PM", "Wed 9 Dec 12:32 PM")
    if (lower.ends_with(" am") || lower.ends_with(" pm"))
        && trimmed.contains(':')
        && trimmed.len() <= 28
    {
        return true;
    }

    // Pure URLs or video player chrome
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return trimmed.split_whitespace().count() == 1;
    }
    if matches!(
        lower.as_str(),
        "skip ad"
            | "subscribe"
            | "share"
            | "download"
            | "close"
            | "cancel"
            | "done"
            | "ok"
            | "file edit view"
    ) {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_lines_convert_tall_top_line_to_heading_and_bullets_to_list() {
        let lines = vec![
            OcrLine {
                text: "?".to_string(),
                x: 0.9,
                y: 0.92,
                width: 0.03,
                height: 0.04,
            },
            OcrLine {
                text: "12:32 PM".to_string(),
                x: 0.82,
                y: 0.97,
                width: 0.1,
                height: 0.025,
            },
            OcrLine {
                text: "Neural".to_string(),
                x: 0.1,
                y: 0.85,
                width: 0.14,
                height: 0.085,
            },
            OcrLine {
                text: "Networks".to_string(),
                x: 0.25,
                y: 0.852,
                width: 0.18,
                height: 0.084,
            },
            OcrLine {
                text: "• Backpropagation adjusts weights".to_string(),
                x: 0.12,
                y: 0.65,
                width: 0.5,
                height: 0.042,
            },
            OcrLine {
                text: "using the chain rule".to_string(),
                x: 0.14,
                y: 0.60,
                width: 0.35,
                height: 0.041,
            },
            OcrLine {
                text: "• Activation functions add non-linearity".to_string(),
                x: 0.12,
                y: 0.50,
                width: 0.55,
                height: 0.041,
            },
            OcrLine {
                text: "- ReLU prevents vanishing gradients".to_string(),
                x: 0.18,
                y: 0.44,
                width: 0.45,
                height: 0.04,
            },
            OcrLine {
                text: "3 / 15".to_string(),
                x: 0.9,
                y: 0.03,
                width: 0.06,
                height: 0.022,
            },
        ];

        let md = ocr_lines_to_markdown(&lines, Some("Slide 1"));
        assert!(md.starts_with("# Neural Networks"), "got:\n{md}");
        assert!(
            md.contains("- Backpropagation adjusts weights using the chain rule"),
            "wrapped bullet should merge:\n{md}"
        );
        assert!(
            md.contains("  - ReLU prevents vanishing gradients"),
            "indented sub-bullet should preserve hierarchy:\n{md}"
        );
        assert!(!md.contains("12:32 PM"));
        assert!(!md.contains("3 / 15"));
        assert!(!md.contains("\n?\n"));
    }
}
