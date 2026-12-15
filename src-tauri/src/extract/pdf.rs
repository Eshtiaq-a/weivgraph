//! Page-aware PDF reader with native macOS `PDFKit` + `Apple Vision` OCR fallback
//! for scanned/image-only pages, `lopdf` fallback for non-macOS, and an Academic PDF
//! Structure Normalizer (ligatures, de-hyphenation, inline citation stripping, numbered
//! section headings, theorem/definition callouts, and References/Bibliography cutoff).

use lopdf::Document;

use crate::db::model::ExtractBlock;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::text::{assemble_blocks, chunk_page};

#[cfg(target_os = "macos")]
const MAX_PDFKIT_PAGES: usize = 60;

#[cfg(target_os = "macos")]
const PDFKIT_EXTRACT_JXA: &str = r#"
ObjC.import("Foundation");
ObjC.import("PDFKit");
ObjC.import("AppKit");
ObjC.import("Vision");

function ocrPage(page) {
  try {
    const bounds = page.boundsForBox($.kPDFDisplayBoxMediaBox);
    const scale = 2.0;
    const w = Math.min(Math.max(Number(bounds.size.width) * scale, 600), 2200);
    const h = Math.min(Math.max(Number(bounds.size.height) * scale, 600), 2200);
    const img = page.thumbnailOfSizeForBox($.NSMakeSize(w, h), $.kPDFDisplayBoxMediaBox);
    if (!img) return "";
    const tiff = img.TIFFRepresentation;
    if (!tiff) return "";
    const req = $.VNRecognizeTextRequest.alloc.init;
    req.recognitionLevel = 0;
    req.usesLanguageCorrection = true;
    const handler = $.VNImageRequestHandler.alloc.initWithDataOptions(tiff, $.NSDictionary.dictionary);
    handler.performRequestsError($.NSArray.arrayWithObject(req), null);
    const res = req.results;
    if (!res) return "";
    const lines = [];
    for (let i = 0; i < res.count; i++) {
      const obs = res.objectAtIndex(i);
      const top = obs.topCandidates(1);
      if (top && top.count > 0) {
        lines.push(ObjC.unwrap(top.objectAtIndex(0).string));
      }
    }
    return lines.join("\n");
  } catch (e) {
    return "";
  }
}

function run(argv) {
  if (!argv || argv.length === 0) return JSON.stringify({ error: "missing path" });
  const maxPages = argv.length > 1 ? parseInt(argv[1], 10) : 60;
  const url = $.NSURL.fileURLWithPath(argv[0]);
  const doc = $.PDFDocument.alloc.initWithURL(url);
  if (!doc || doc.isNil()) {
    return JSON.stringify({ error: "unreadable" });
  }
  const count = Math.min(Number(doc.pageCount), maxPages);
  const pages = [];
  for (let i = 0; i < count; i++) {
    const page = doc.pageAtIndex(i);
    if (!page || page.isNil()) continue;
    let text = "";
    const raw = page.string;
    if (raw && !raw.isNil()) {
      text = ObjC.unwrap(raw);
    }
    const alnum = (text.match(/[A-Za-z0-9]/g) || []).length;
    if (alnum < 20) {
      const ocr = ocrPage(page);
      if (ocr && ocr.length > text.length) {
        text = ocr;
      }
    }
    pages.push({ page: i + 1, text: text });
  }
  return JSON.stringify({ pages: pages });
}
"#;

pub fn extract_pdf(bytes: &[u8]) -> Result<(String, Vec<ExtractBlock>), AppError> {
    extract_pdf_limited(bytes, limits::EXTRACT_CHUNK_CHARS)
}

pub fn extract_pdf_limited(
    bytes: &[u8],
    chunk_chars: usize,
) -> Result<(String, Vec<ExtractBlock>), AppError> {
    // Validate PDF header first so clearly corrupt bytes fail fast.
    if !bytes.starts_with(b"%PDF-") {
        return Err(AppError::validation("PDF could not be read"));
    }

    let raw_pages = extract_raw_pages(bytes)?;
    let mut blocks = Vec::new();
    let mut extracted_chars = 0usize;
    let total_pages = raw_pages.len();
    let mut hit_references = false;

    for (idx, (page_number, raw_text)) in raw_pages.into_iter().enumerate() {
        if hit_references {
            break;
        }
        if page_number < 1 {
            return Err(AppError::validation("PDF page number is invalid"));
        }
        let allow_ref_cutoff = total_pages >= 2 && (idx + 1) * 100 / total_pages.max(1) >= 35;
        let (normalized, cut) = normalize_academic_pdf_page(&raw_text, allow_ref_cutoff);
        if cut {
            hit_references = true;
        }
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            continue;
        }
        extracted_chars = extracted_chars.saturating_add(char_len(trimmed));
        if extracted_chars > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
            return Err(AppError::validation("extracted text is too long"));
        }
        blocks.extend(chunk_page(page_number, trimmed, chunk_chars));
    }
    assemble_blocks(blocks)
}

fn extract_raw_pages(bytes: &[u8]) -> Result<Vec<(i64, String)>, AppError> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(pages) = extract_pages_via_pdfkit(bytes) {
            if !pages.is_empty() {
                return Ok(pages);
            }
        }
    }
    extract_pages_via_lopdf(bytes)
}

#[cfg(target_os = "macos")]
fn extract_pages_via_pdfkit(bytes: &[u8]) -> Result<Vec<(i64, String)>, AppError> {
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct PdfKitPage {
        page: i64,
        text: String,
    }
    #[derive(Deserialize)]
    struct PdfKitOutput {
        pages: Option<Vec<PdfKitPage>>,
        error: Option<String>,
    }

    let tmp_path = std::env::temp_dir().join(format!("weivgraph-pdf-{}.pdf", uuid::Uuid::new_v4()));
    std::fs::write(&tmp_path, bytes)
        .map_err(|err| AppError::io(format!("failed to stage PDF for PDFKit: {err}")))?;

    let path_str = tmp_path
        .to_str()
        .ok_or_else(|| AppError::io("temp PDF path is not UTF-8"))?;
    let max_pages_arg = MAX_PDFKIT_PAGES.to_string();
    let output = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-l",
            "JavaScript",
            "-e",
            PDFKIT_EXTRACT_JXA,
            "--",
            path_str,
            &max_pages_arg,
        ])
        .output();
    let _ = std::fs::remove_file(&tmp_path);

    let output = output.map_err(|err| AppError::io(format!("PDFKit invocation failed: {err}")))?;
    if !output.status.success() {
        return Err(AppError::validation("PDF could not be read"));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: PdfKitOutput = serde_json::from_str(stdout.trim())
        .map_err(|_| AppError::validation("PDF could not be read"))?;
    if parsed.error.is_some() {
        return Err(AppError::validation("PDF could not be read"));
    }
    Ok(parsed
        .pages
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.page, p.text))
        .collect())
}

fn extract_pages_via_lopdf(bytes: &[u8]) -> Result<Vec<(i64, String)>, AppError> {
    let document =
        Document::load_mem(bytes).map_err(|_| AppError::validation("PDF could not be read"))?;
    let mut page_numbers: Vec<u32> = document.get_pages().keys().copied().collect();
    page_numbers.sort_unstable();
    let mut pages = Vec::with_capacity(page_numbers.len());
    for page in page_numbers {
        let text = document
            .extract_text(&[page])
            .map_err(|_| AppError::validation("PDF could not be read"))?;
        pages.push((i64::from(page), text));
    }
    Ok(pages)
}

/// Normalize academic PDF page text:
/// 1. Replace PDF ligatures (`ﬁ`, `ﬂ`, `ﬀ`, `ﬃ`, `ﬄ`) & smart quotes.
/// 2. Rejoin line-break hyphenated words (`algo-\nrithm` → `algorithm`).
/// 3. Truncate trailing `References` / `Bibliography` / `Works Cited` sections when enabled.
/// 4. Strip inline academic citations (`[1]`, `[1, 2]`, `(Vaswani et al., 2017)`).
/// 5. Promote numbered academic headings (`2.1 Multi-Head Attention` → `### Multi-Head Attention`)
///    and textbook callouts (`Definition 2.1 (Big-O): ...` → `Big-O: ...`).
pub fn normalize_academic_pdf_page(raw: &str, allow_ref_cutoff: bool) -> (String, bool) {
    let ligature_fixed = raw
        .replace(['\0', '\r'], "\n")
        .replace('\u{FB01}', "fi")
        .replace('\u{FB02}', "fl")
        .replace('\u{FB00}', "ff")
        .replace('\u{FB03}', "ffi")
        .replace('\u{FB04}', "ffl")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201C}', '\u{201D}'], "\"");

    // Rejoin hyphenated line breaks (`word-\nnext` → `wordnext`).
    let mut dehyphenated = String::with_capacity(ligature_fixed.len());
    let raw_lines: Vec<&str> = ligature_fixed.lines().collect();
    let mut i = 0;
    while i < raw_lines.len() {
        let line = raw_lines[i].trim_end();
        if line.ends_with('-')
            && !line.ends_with(" -")
            && i + 1 < raw_lines.len()
            && raw_lines[i + 1]
                .trim_start()
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase())
        {
            dehyphenated.push_str(&line[..line.len() - 1]);
            dehyphenated.push_str(raw_lines[i + 1].trim_start());
            dehyphenated.push('\n');
            i += 2;
        } else {
            dehyphenated.push_str(line);
            dehyphenated.push('\n');
            i += 1;
        }
    }

    let mut out_lines: Vec<String> = Vec::new();
    let mut hit_references = false;

    for raw_line in dehyphenated.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            out_lines.push(String::new());
            continue;
        }

        // Stop extracting when hitting trailing References / Bibliography section.
        if allow_ref_cutoff && is_references_heading(line) {
            hit_references = true;
            break;
        }

        // Skip boilerplate conference headers, emails, copyright notices, and arXiv stamps.
        if is_academic_boilerplate_line(line) {
            continue;
        }

        // Promote textbook callouts like `Definition 2.1 (Big-O Notation): ...`
        if let Some(promoted) = promote_academic_callout(line) {
            out_lines.push(strip_inline_citations(&promoted));
            continue;
        }

        // Promote numbered academic section headers (`2.1 Scaled Dot-Product Attention` → `### ...`)
        if let Some(heading) = promote_numbered_section_heading(line) {
            out_lines.push(heading);
            continue;
        }

        out_lines.push(strip_inline_citations(line));
    }

    (out_lines.join("\n").trim().to_string(), hit_references)
}

fn is_references_heading(line: &str) -> bool {
    let clean = line
        .trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ' ' | '#'))
        .trim()
        .to_ascii_lowercase();
    matches!(
        clean.as_str(),
        "references" | "bibliography" | "works cited" | "acknowledgments" | "acknowledgements"
    )
}

fn is_academic_boilerplate_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("published as a conference paper")
        || lower.starts_with("preprint.")
        || lower.starts_with("under review")
        || lower.starts_with("copyright ©")
        || lower.starts_with("© ")
        || lower.starts_with("proceedings of ")
        || lower.starts_with("arxiv:")
        || lower.starts_with("doi:")
        || lower.starts_with("issn ")
        || lower.starts_with("isbn ")
    {
        return true;
    }
    // Author email lines (e.g. `vaswani@google.com, noam@google.com`)
    if line.contains('@') && line.split_whitespace().count() <= 6 && !line.ends_with('.') {
        return true;
    }
    false
}

/// Converts `Definition 2.1 (Big-O Notation): ...` or `Theorem 3 (Bayes' Theorem). ...`
/// into `Big-O Notation: ...` so the local engine extracts it as a high-salience defined concept.
fn promote_academic_callout(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    for prefix in [
        "definition ",
        "theorem ",
        "lemma ",
        "proposition ",
        "corollary ",
        "axiom ",
        "principle ",
    ] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let orig_rest = &line[prefix.len()..];
            // Check for parenthesized concept name: `2.1 (Big-O Notation): ...`
            if let (Some(open), Some(close)) = (orig_rest.find('('), orig_rest.find(')')) {
                if close > open + 2 && open <= 10 {
                    let name = orig_rest[open + 1..close].trim();
                    let body = orig_rest[close + 1..]
                        .trim_start_matches([':', '.', ' ', '—', '–', '-'])
                        .trim();
                    if !name.is_empty() && !body.is_empty() {
                        return Some(format!("{name}: {body}"));
                    }
                }
            }
            // Otherwise if `Definition: ...` without parens, keep clean body
            if let Some((_, body)) = orig_rest.split_once(':') {
                let b = body.trim();
                if !b.is_empty() && rest.len() > 2 {
                    return Some(b.to_string());
                }
            }
        }
    }
    None
}

/// Converts numbered academic headings like `2. Attention Mechanisms` or `3.2.1 Layer Normalization`
/// into Markdown headings (`## Attention Mechanisms` / `### Layer Normalization`).
fn promote_numbered_section_heading(line: &str) -> Option<String> {
    let mut parts = line.splitn(2, char::is_whitespace);
    let num_tok = parts.next()?;
    let title = parts.next()?.trim();
    if title.is_empty()
        || title.len() > 68
        || title.split_whitespace().count() > 8
        || title.ends_with(['.', ',', ';', '?', '!'])
    {
        return None;
    }
    // Check section number format: `1`, `1.`, `2.1`, `3.2.1.`
    let clean_num = num_tok.trim_end_matches('.');
    if clean_num.is_empty()
        || !clean_num.chars().all(|c| c.is_ascii_digit() || c == '.')
        || !clean_num.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }
    let first_ch = title.chars().next()?;
    if !first_ch.is_ascii_uppercase() {
        return None;
    }
    let depth = clean_num.split('.').count();
    let hashes = match depth {
        1 => "##",
        2 => "###",
        _ => "####",
    };
    Some(format!("{hashes} {title}"))
}

/// Strip inline academic citations like `[1]`, `[1, 2, 14]`, `[3-7]`, and `(Vaswani et al., 2017)`.
pub fn strip_inline_citations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == ']') {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let is_num_cite = !inner.is_empty()
                    && inner.len() <= 20
                    && inner
                        .chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '–' | ';'))
                    && inner.chars().any(|c| c.is_ascii_digit());
                if is_num_cite {
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        if chars[i] == '(' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == ')') {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let lower = inner.to_ascii_lowercase();
                let has_year = inner.split(|c: char| !c.is_ascii_digit()).any(|tok| {
                    tok.len() == 4 && tok.parse::<u32>().is_ok_and(|y| (1900..=2099).contains(&y))
                });
                let is_author_year = has_year
                    && inner.len() <= 64
                    && (lower.contains("et al") || inner.contains(',') || inner.contains('&'));
                if is_author_year {
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    // Collapse any double spaces left behind by stripped citations.
    let mut collapsed = String::with_capacity(out.len());
    let mut prev_space = false;
    for ch in out.chars() {
        if ch == ' ' {
            if !prev_space {
                collapsed.push(' ');
            }
            prev_space = true;
        } else {
            if prev_space && matches!(ch, '.' | ',' | ';' | ':') && collapsed.ends_with(' ') {
                collapsed.pop();
            }
            collapsed.push(ch);
            prev_space = false;
        }
    }
    collapsed.trim().to_string()
}

#[cfg(test)]
pub(crate) fn sample_pdf(pages: &[&str]) -> Vec<u8> {
    tests::sample_pdf(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Document, Object, Stream};

    fn page_content(text: &str) -> Vec<u8> {
        // Each line is its own text object. lopdf only inserts a newline at
        // `ET`, so a single `BT`/`ET` block would glue every line together and
        // hide the References heading from the academic cutoff.
        let mut ops = String::new();
        let mut y = 740i32;
        for (idx, line) in text.lines().enumerate() {
            if idx > 0 {
                y -= 16;
            }
            let escaped = line
                .replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)");
            ops.push_str(&format!("BT /F1 12 Tf 72 {y} Td ({escaped}) Tj ET "));
        }
        ops.into_bytes()
    }

    pub(super) fn sample_pdf(pages: &[&str]) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let mut kids = Vec::new();
        for text in pages {
            let content_id = doc.add_object(Stream::new(dictionary! {}, page_content(text)));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "Contents" => content_id,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            });
            kids.push(page_id.into());
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => pages.len() as i64,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("write pdf");
        bytes
    }

    #[test]
    fn pages_stay_numbered_and_long_pages_split() {
        let long = "alpha ".repeat(20);
        let bytes = sample_pdf(&["Chlorophyll", long.trim()]);
        let (text, blocks) = extract_pdf_limited(&bytes, 24).unwrap();
        assert!(text.contains("Chlorophyll"));
        assert!(text.contains("alpha"));
        assert_eq!(blocks[0].kind, "page");
        assert_eq!(blocks[0].page, Some(1));
        assert_eq!(blocks[0].text, "Chlorophyll");
        assert!(blocks.len() > 2);
        assert!(blocks.iter().skip(1).all(|block| block.page == Some(2)));
        assert!(blocks.iter().all(|block| char_len(&block.text) <= 24));
        let joined = blocks
            .iter()
            .filter(|block| block.page == Some(2))
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(joined.contains("alpha"));
    }

    #[test]
    fn a_corrupt_file_is_rejected() {
        let err = extract_pdf(b"%PDF-1.4 not a real xref").unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        assert!(err.message.contains("could not be read"));
    }

    #[test]
    fn normalizes_academic_pdf_sections_callouts_ligatures_and_stops_at_references() {
        let raw = "\
Published as a conference paper at ICLR 2024
author@stanford.edu
2. Attention Mechanisms
2.1 Scaled Dot-Product Attention
Self-attention computes compati-\nbility scores using ef\u{FB01}cient matrix multiplication [1, 2] (Vaswani et al., 2017).
Definition 2.1 (Multi-Head Attention): Projects queries, keys, and values into parallel subspaces.
References
[1] Vaswani et al. Attention Is All You Need.
";
        let (norm, cut) = normalize_academic_pdf_page(raw, true);
        assert!(cut, "should cut off at References");
        assert!(norm.contains("## Attention Mechanisms"), "got:\n{norm}");
        assert!(
            norm.contains("### Scaled Dot-Product Attention"),
            "got:\n{norm}"
        );
        assert!(norm.contains("compatibility"), "de-hyphenated:\n{norm}");
        assert!(norm.contains("efficient"), "ligature normalized:\n{norm}");
        assert!(
            norm.contains("Multi-Head Attention: Projects queries"),
            "callout promoted:\n{norm}"
        );
        assert!(!norm.contains("[1, 2]"));
        assert!(!norm.contains("Vaswani et al."));
        assert!(!norm.contains("ICLR 2024"));
        assert!(!norm.contains("author@stanford.edu"));
    }
}
