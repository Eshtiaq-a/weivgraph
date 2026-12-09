//! Offline macOS Apple Vision OCR (`VNRecognizeTextRequest`) via JXA.
//! Runs locally on the Apple Silicon Neural Engine / CPU in ~150-300ms with
//! zero model downloads, zero API keys, and zero Xcode dependencies.

use std::path::Path;

use serde::Deserialize;

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OcrLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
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

#[cfg(not(target_os = "macos"))]
pub fn extract_image_ocr(_path: &Path) -> Result<Vec<OcrLine>, AppError> {
    Err(AppError::unsupported(
        "Local Apple Vision OCR is only available on macOS",
    ))
}

/// Convert bounding-box OCR lines into structured Markdown so the local graph
/// engine preserves slide titles, section headings, and bullet points.
pub fn ocr_lines_to_markdown(lines: &[OcrLine], fallback_title: Option<&str>) -> String {
    if lines.is_empty() {
        return fallback_title
            .map(|t| format!("# {}", t.trim()))
            .unwrap_or_default();
    }

    // Apple Vision origin is bottom-left: sort top-to-bottom (y descending), then left-to-right.
    let mut sorted: Vec<&OcrLine> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    sorted.sort_by(|a, b| {
        let y_diff = b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal);
        if (b.y - a.y).abs() < 0.015 {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            y_diff
        }
    });

    let mut heights: Vec<f64> = sorted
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

    let mut md_lines: Vec<String> = Vec::new();
    let mut saw_h1 = false;

    for (idx, line) in sorted.iter().enumerate() {
        let text = line.text.trim();
        // Skip lone punctuation / UI chrome glyphs like "?" or "×"
        if text.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
            continue;
        }
        let word_count = text.split_whitespace().count();
        let is_large = line.height >= median_h * 1.25 && word_count <= 14;
        let is_top_title =
            !saw_h1 && idx <= 2 && word_count <= 12 && line.height >= median_h * 1.08;

        if !saw_h1 && (is_large || is_top_title) {
            md_lines.push(format!("# {text}"));
            saw_h1 = true;
        } else if is_large {
            md_lines.push(format!("## {text}"));
        } else if text.starts_with("• ")
            || text.starts_with("- ")
            || text.starts_with("* ")
            || text.starts_with("▪ ")
        {
            let cleaned = text.trim_start_matches(['•', '-', '*', '▪', ' ']);
            md_lines.push(format!("- {cleaned}"));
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
                height: 0.04,
            },
            OcrLine {
                text: "Neural Networks".to_string(),
                x: 0.1,
                y: 0.85,
                height: 0.085,
            },
            OcrLine {
                text: "• Backpropagation adjusts weights".to_string(),
                x: 0.12,
                y: 0.65,
                height: 0.042,
            },
            OcrLine {
                text: "• Activation functions add non-linearity".to_string(),
                x: 0.12,
                y: 0.55,
                height: 0.041,
            },
        ];

        let md = ocr_lines_to_markdown(&lines, Some("Slide 1"));
        assert!(md.starts_with("# Neural Networks"));
        assert!(md.contains("- Backpropagation adjusts weights"));
        assert!(md.contains("- Activation functions add non-linearity"));
        assert!(!md.contains("\n?\n"));
    }
}
