use rusqlite::{params, Connection};

use crate::db::jsonutil::write_json;
use crate::db::model::ExtractedContent;
use crate::db::time::parse_timestamp;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::super::map_db;

pub fn insert(conn: &Connection, extract: &ExtractedContent) -> Result<(), AppError> {
    if char_len(&extract.text) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
        return Err(AppError::validation("extracted text is too long"));
    }
    for block in &extract.blocks {
        if !limits::BLOCK_KINDS.contains(&block.kind.as_str()) {
            return Err(AppError::validation("unknown extract block kind"));
        }
        if char_len(&block.text) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
            return Err(AppError::validation("extract block text is too long"));
        }
        if let Some(page) = block.page {
            if page < 1 {
                return Err(AppError::validation("extract block page must be positive"));
            }
        }
    }
    parse_timestamp(&extract.extracted_at)?;
    let blocks_json = write_json(&extract.blocks, "blocks_json")?;
    conn.execute(
        "INSERT INTO extracted_contents (id, source_id, text, blocks_json, extracted_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            extract.id,
            extract.source_id,
            extract.text,
            blocks_json,
            extract.extracted_at
        ],
    )
    .map_err(map_db)?;
    Ok(())
}
