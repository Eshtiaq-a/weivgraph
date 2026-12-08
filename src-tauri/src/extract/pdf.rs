//! Page-aware PDF text. Each page is split into chunks that keep that page number.
//! A document over the extract cap is refused.

use lopdf::Document;

use crate::db::model::ExtractBlock;
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::text::{assemble_blocks, chunk_page};

pub fn extract_pdf(bytes: &[u8]) -> Result<(String, Vec<ExtractBlock>), AppError> {
    extract_pdf_limited(bytes, limits::EXTRACT_CHUNK_CHARS)
}

pub fn extract_pdf_limited(
    bytes: &[u8],
    chunk_chars: usize,
) -> Result<(String, Vec<ExtractBlock>), AppError> {
    let document =
        Document::load_mem(bytes).map_err(|_| AppError::validation("PDF could not be read"))?;
    let mut page_numbers: Vec<u32> = document.get_pages().keys().copied().collect();
    page_numbers.sort_unstable();
    let mut blocks = Vec::new();
    let mut extracted_chars = 0usize;
    for page in page_numbers {
        let text = document
            .extract_text(&[page])
            .map_err(|_| AppError::validation("PDF could not be read"))?;
        let page_number = i64::from(page);
        if page_number < 1 {
            return Err(AppError::validation("PDF page number is invalid"));
        }
        extracted_chars = extracted_chars.saturating_add(char_len(text.trim()));
        if extracted_chars > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
            return Err(AppError::validation("extracted text is too long"));
        }
        blocks.extend(chunk_page(page_number, &text, chunk_chars));
    }
    assemble_blocks(blocks)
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
        format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET").into_bytes()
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
}
