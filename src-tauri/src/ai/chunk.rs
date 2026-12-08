//! Paragraph- and page-aware chunking for multi-source `ai_generate`.

use crate::db::model::ExtractBlock;
use crate::limits::char_len;

pub const CHUNK_TARGET_CHARS: usize = 12_000;
pub const MAX_GENERATE_CHUNKS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChunk {
    pub source_id: Option<String>,
    pub title: Option<String>,
    pub text: String,
}

/// Format extracted blocks into text while preserving `[Page N]` markers and headings.
pub fn format_extracted_blocks(fallback_text: &str, blocks: &[ExtractBlock]) -> String {
    if blocks.is_empty() {
        return fallback_text.trim().to_string();
    }
    let mut parts = Vec::with_capacity(blocks.len());
    let mut current_page: Option<i64> = None;

    for block in blocks {
        let piece = block.text.trim();
        if piece.is_empty() {
            continue;
        }
        let mut formatted = String::new();
        if let Some(page) = block.page {
            if current_page != Some(page) {
                formatted.push_str(&format!("[Page {page}]\n"));
                current_page = Some(page);
            }
        }
        if block.kind == "heading" {
            formatted.push_str("## ");
        }
        formatted.push_str(piece);
        parts.push(formatted);
    }

    if parts.is_empty() {
        fallback_text.trim().to_string()
    } else {
        parts.join("\n\n")
    }
}

/// Split `text` into chunks of ~`target_chars` on paragraph (`\n\n`) boundaries.
pub fn chunk_text(text: &str, target_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || target_chars == 0 {
        return Vec::new();
    }
    if char_len(trimmed) <= target_chars {
        return vec![trimmed.to_string()];
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_chars = 0usize;

    for raw_para in trimmed.split("\n\n") {
        let para = raw_para.trim();
        if para.is_empty() {
            continue;
        }
        let para_chars = char_len(para);

        if para_chars > target_chars {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
                current_chars = 0;
            }
            for piece in split_long_paragraph(para, target_chars) {
                chunks.push(piece);
            }
            continue;
        }

        let sep_chars = if current.is_empty() { 0 } else { 2 };
        if !current.is_empty() && current_chars + sep_chars + para_chars > target_chars {
            chunks.push(std::mem::take(&mut current));
            current_chars = 0;
        }

        if !current.is_empty() {
            current.push_str("\n\n");
            current_chars += 2;
        }
        current.push_str(para);
        current_chars += para_chars;
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    chunks
}

fn split_long_paragraph(text: &str, target_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        if char_len(rest) <= target_chars {
            out.push(rest.to_string());
            break;
        }
        let (head, _) = split_at_char_count(rest, target_chars);
        let half = head.len() / 2;
        let split_byte = head[half..]
            .rfind(char::is_whitespace)
            .map(|rel| half + rel)
            .filter(|idx| *idx > 0)
            .unwrap_or(head.len());
        let (piece, tail) = rest.split_at(split_byte);
        let piece_trimmed = piece.trim();
        if piece_trimmed.is_empty() {
            let (one, next) = split_at_char_count(rest, 1);
            out.push(one.to_string());
            rest = next.trim_start();
        } else {
            out.push(piece_trimmed.to_string());
            rest = tail.trim_start();
        }
    }
    out
}

fn split_at_char_count(text: &str, max_chars: usize) -> (&str, &str) {
    let mut byte_idx = text.len();
    for (count, (idx, _)) in text.char_indices().enumerate() {
        if count == max_chars {
            byte_idx = idx;
            break;
        }
    }
    text.split_at(byte_idx)
}

pub fn cap_chunks(
    mut chunks: Vec<TextChunk>,
    max_chunks: usize,
) -> (Vec<TextChunk>, Option<String>) {
    if chunks.len() <= max_chunks {
        return (chunks, None);
    }
    let total = chunks.len();
    chunks.truncate(max_chunks);
    let warning =
        format!("Input spanned {total} segments; analyzed the first {max_chunks} segments.");
    (chunks, Some(warning))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_page_markers_and_headings() {
        let blocks = vec![
            ExtractBlock {
                kind: "page".to_string(),
                text: "First page part A.".to_string(),
                page: Some(1),
            },
            ExtractBlock {
                kind: "page".to_string(),
                text: "First page part B.".to_string(),
                page: Some(1),
            },
            ExtractBlock {
                kind: "page".to_string(),
                text: "Second page body.".to_string(),
                page: Some(2),
            },
        ];
        let formatted = format_extracted_blocks("", &blocks);
        assert_eq!(formatted.matches("[Page 1]").count(), 1);
        assert_eq!(formatted.matches("[Page 2]").count(), 1);
        assert!(formatted.contains("First page part B."));
        assert!(formatted.contains("[Page 2]\nSecond page body."));
    }

    #[test]
    fn chunks_on_paragraph_boundaries_and_caps_total() {
        let p1 = "Alpha ".repeat(40);
        let p2 = "Beta ".repeat(40);
        let p3 = "Gamma ".repeat(40);
        let joined = format!("{}\n\n{}\n\n{}", p1.trim(), p2.trim(), p3.trim());
        let pieces = chunk_text(&joined, 300);
        assert_eq!(pieces.len(), 3);
        assert!(pieces[0].starts_with("Alpha"));
        assert!(pieces[1].starts_with("Beta"));
        assert!(pieces[2].starts_with("Gamma"));

        let items: Vec<TextChunk> = (0..10)
            .map(|idx| TextChunk {
                source_id: None,
                title: None,
                text: format!("Chunk {idx}"),
            })
            .collect();
        let (capped, warning) = cap_chunks(items, MAX_GENERATE_CHUNKS);
        assert_eq!(capped.len(), MAX_GENERATE_CHUNKS);
        assert!(warning.unwrap().contains("10 segments"));
    }
}
