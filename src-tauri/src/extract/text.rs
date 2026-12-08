//! Plain text and Markdown become paragraph and heading blocks.
//! Long blocks are split on a character budget. Nothing under the extract cap is dropped.

use crate::db::model::ExtractBlock;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::classify::ImportType;

pub fn extract_document(
    import_type: ImportType,
    bytes: &[u8],
) -> Result<(String, Vec<ExtractBlock>), AppError> {
    extract_document_limited(import_type, bytes, limits::EXTRACT_CHUNK_CHARS)
}

pub fn extract_document_limited(
    import_type: ImportType,
    bytes: &[u8],
    chunk_chars: usize,
) -> Result<(String, Vec<ExtractBlock>), AppError> {
    let text = decode_text(bytes)?;
    if char_len(&text) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
        return Err(AppError::validation("extracted text is too long"));
    }
    let blocks = match import_type {
        ImportType::Markdown => markdown_blocks(&text, chunk_chars),
        ImportType::PlainText => paragraph_blocks(&text, chunk_chars),
        ImportType::Pdf | ImportType::Png | ImportType::Jpeg | ImportType::Webp => {
            return Err(AppError::validation(
                "text extraction does not accept this type",
            ));
        }
    };
    assemble_blocks(blocks)
}

pub fn chunk_page(page: i64, text: &str, chunk_chars: usize) -> Vec<ExtractBlock> {
    chunk_piece("page", Some(page), text, chunk_chars)
}

fn decode_text(bytes: &[u8]) -> Result<String, AppError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| AppError::validation("text file is not valid UTF-8"))?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn markdown_blocks(text: &str, chunk_chars: usize) -> Vec<ExtractBlock> {
    let mut blocks = Vec::new();
    let mut paragraph = String::new();
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks, chunk_chars);
            continue;
        }
        if let Some(heading) = markdown_heading(line) {
            flush_paragraph(&mut paragraph, &mut blocks, chunk_chars);
            blocks.extend(chunk_piece("heading", None, heading, chunk_chars));
            continue;
        }
        if !paragraph.is_empty() {
            paragraph.push('\n');
        }
        paragraph.push_str(line.trim_end());
    }
    flush_paragraph(&mut paragraph, &mut blocks, chunk_chars);
    blocks
}

fn paragraph_blocks(text: &str, chunk_chars: usize) -> Vec<ExtractBlock> {
    let mut blocks = Vec::new();
    let mut paragraph = String::new();
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks, chunk_chars);
            continue;
        }
        if !paragraph.is_empty() {
            paragraph.push('\n');
        }
        paragraph.push_str(line.trim_end());
    }
    flush_paragraph(&mut paragraph, &mut blocks, chunk_chars);
    blocks
}

fn flush_paragraph(paragraph: &mut String, blocks: &mut Vec<ExtractBlock>, chunk_chars: usize) {
    if !paragraph.trim().is_empty() {
        blocks.extend(chunk_piece("paragraph", None, paragraph, chunk_chars));
    }
    paragraph.clear();
}

fn markdown_heading(line: &str) -> Option<&str> {
    let trimmed = line.trim_end();
    let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = trimmed[hashes..].strip_prefix(' ')?;
    let heading = rest.trim();
    if heading.is_empty() {
        None
    } else {
        Some(heading)
    }
}

pub fn chunk_piece(
    kind: &str,
    page: Option<i64>,
    text: &str,
    chunk_chars: usize,
) -> Vec<ExtractBlock> {
    let mut blocks = Vec::new();
    let mut rest = text.trim();
    if rest.is_empty() || chunk_chars == 0 {
        return blocks;
    }
    while !rest.is_empty() {
        if char_len(rest) <= chunk_chars {
            blocks.push(block(kind, page, rest));
            break;
        }
        let boundary = prefer_boundary(rest, chunk_chars);
        let (head, tail) = rest.split_at(boundary);
        let head = head.trim();
        if head.is_empty() {
            let (one, next) = split_chars(rest, 1);
            blocks.push(block(kind, page, one));
            rest = next.trim_start();
            continue;
        }
        blocks.push(block(kind, page, head));
        rest = tail.trim_start();
    }
    blocks
}

fn prefer_boundary(text: &str, limit: usize) -> usize {
    let (head, _) = split_chars(text, limit);
    let half = head.len() / 2;
    if let Some(rel) = head[half..].rfind(char::is_whitespace) {
        let boundary = half + rel;
        if boundary > 0 {
            return boundary;
        }
    }
    head.len()
}

fn split_chars(text: &str, max_chars: usize) -> (&str, &str) {
    let mut end = text.len();
    for (count, (index, _)) in text.char_indices().enumerate() {
        if count == max_chars {
            end = index;
            break;
        }
    }
    text.split_at(end)
}

fn block(kind: &str, page: Option<i64>, text: &str) -> ExtractBlock {
    ExtractBlock {
        kind: kind.to_string(),
        text: text.to_string(),
        page,
    }
}

pub(crate) fn assemble_blocks(
    blocks: Vec<ExtractBlock>,
) -> Result<(String, Vec<ExtractBlock>), AppError> {
    if blocks.len() > limits::MAX_EXTRACT_BLOCKS {
        return Err(AppError::validation("extracted text has too many blocks"));
    }
    let text = blocks
        .iter()
        .map(|block| block.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if char_len(&text) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
        return Err(AppError::validation("extracted text is too long"));
    }
    Ok((text, blocks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_keeps_headings_and_plain_text_does_not() {
        let markdown = b"# Plants\n\nChlorophyll captures light.\n\n## Energy\nStored in sugar.\n";
        let (text, blocks) = extract_document(ImportType::Markdown, markdown).unwrap();
        assert_eq!(blocks[0].kind, "heading");
        assert_eq!(blocks[0].text, "Plants");
        assert!(blocks[0].page.is_none());
        assert_eq!(blocks[1].kind, "paragraph");
        assert_eq!(blocks[1].text, "Chlorophyll captures light.");
        assert_eq!(blocks[2].text, "Energy");
        assert_eq!(blocks[3].text, "Stored in sugar.");
        assert!(text.contains("Chlorophyll captures light."));
        assert!(!text.contains("# Plants"));

        let plain = extract_document(ImportType::PlainText, b"# Not a heading\n\nNext.").unwrap();
        assert_eq!(plain.1[0].kind, "paragraph");
        assert_eq!(plain.1[0].text, "# Not a heading");
        assert_eq!(plain.1[1].text, "Next.");
    }

    #[test]
    fn chunks_keep_every_word_and_refuse_text_over_the_cap() {
        let (text, blocks) =
            extract_document_limited(ImportType::PlainText, b"alpha beta gamma", 8).unwrap();
        assert!(blocks.len() >= 2);
        assert!(text.contains("alpha"));
        assert!(text.contains("beta"));
        assert!(text.contains("gamma"));
        for block in &blocks {
            assert!(char_len(&block.text) <= 8);
            assert_eq!(block.kind, "paragraph");
        }

        let packed = "abcdefghi";
        let chunks = chunk_piece("paragraph", None, packed, 4);
        let glued: String = chunks.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(glued, packed);

        let over = "x".repeat(limits::MAX_EXTRACT_CHARS_PER_SOURCE + 1);
        let err = extract_document(ImportType::PlainText, over.as_bytes()).unwrap_err();
        assert!(err.message.contains("too long"));
    }

    #[test]
    fn empty_text_is_ready_for_an_extract_with_no_blocks() {
        let (text, blocks) = extract_document(ImportType::Markdown, b"\n\n").unwrap();
        assert!(text.is_empty());
        assert!(blocks.is_empty());
    }
}
