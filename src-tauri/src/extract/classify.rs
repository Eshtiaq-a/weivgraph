//! Type and size checks for an absolute path the user picked.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::AppError;
use crate::limits::{self, char_len};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportType {
    PlainText,
    Markdown,
    Pdf,
    Png,
    Jpeg,
    Webp,
}

impl ImportType {
    pub fn source_kind(self) -> &'static str {
        match self {
            Self::PlainText | Self::Markdown => "note",
            Self::Pdf => "pdf",
            Self::Png | Self::Jpeg | Self::Webp => "image",
        }
    }

    pub fn mime(self) -> Option<&'static str> {
        match self {
            Self::Png => Some("image/png"),
            Self::Jpeg => Some("image/jpeg"),
            Self::Webp => Some("image/webp"),
            Self::PlainText | Self::Markdown | Self::Pdf => None,
        }
    }

    pub fn is_image(self) -> bool {
        self.mime().is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedFile {
    pub title: String,
    pub import_type: ImportType,
    pub raw_uri: String,
    pub checksum: String,
    pub bytes: Vec<u8>,
}

pub fn read_classified(path: &str) -> Result<ClassifiedFile, AppError> {
    if char_len(path) > limits::MAX_IMPORT_PATH_CHARS {
        return Err(AppError::validation("import path is too long"));
    }
    let original = Path::new(path);
    if !original.is_absolute() {
        return Err(AppError::validation("import paths must be absolute"));
    }
    let canonical = std::fs::canonicalize(original)
        .map_err(|_| AppError::not_found("import path was not found"))?;
    let raw_uri = path_string(&canonical)?;
    if !canonical.is_file() {
        return Err(AppError::validation("import path is not a file"));
    }
    let file_len = canonical
        .metadata()
        .map_err(|err| AppError::io(format!("read import size: {err}")))?
        .len();
    check_size(file_len)?;
    let mut file =
        File::open(&canonical).map_err(|err| AppError::io(format!("open import: {err}")))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|err| AppError::io(format!("read import: {err}")))?;
    check_size(bytes.len() as u64)?;
    let import_type = classify_bytes(&canonical, &bytes)?;
    Ok(ClassifiedFile {
        title: title_from_path(&canonical),
        import_type,
        raw_uri,
        checksum: sha256_hex(&bytes),
        bytes,
    })
}

fn check_size(len: u64) -> Result<(), AppError> {
    if len > limits::MAX_IMPORT_FILE_BYTES as u64 {
        return Err(AppError::validation(format!(
            "import file exceeds {} bytes",
            limits::MAX_IMPORT_FILE_BYTES
        )));
    }
    Ok(())
}

fn classify_bytes(path: &Path, bytes: &[u8]) -> Result<ImportType, AppError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let kind = match extension.as_str() {
        "txt" | "text" => ImportType::PlainText,
        "md" | "markdown" => ImportType::Markdown,
        "pdf" => ImportType::Pdf,
        "png" => ImportType::Png,
        "jpg" | "jpeg" => ImportType::Jpeg,
        "webp" => ImportType::Webp,
        _ => return Err(AppError::validation("unsupported import type")),
    };
    if !signature_matches(kind, bytes) {
        return Err(AppError::validation("file contents do not match the type"));
    }
    Ok(kind)
}

fn signature_matches(kind: ImportType, bytes: &[u8]) -> bool {
    match kind {
        ImportType::PlainText | ImportType::Markdown => is_text_payload(bytes),
        ImportType::Pdf => bytes.starts_with(b"%PDF"),
        ImportType::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        ImportType::Jpeg => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        ImportType::Webp => {
            bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"
        }
    }
}

fn is_text_payload(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"%PDF")
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP")
    {
        return false;
    }
    std::str::from_utf8(bytes).is_ok()
}

fn title_from_path(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .trim();
    let title = if stem.is_empty() { "Untitled" } else { stem };
    title.chars().take(limits::NOTE_TITLE_MAX).collect()
}

fn path_string(path: &Path) -> Result<String, AppError> {
    let raw = path
        .to_str()
        .ok_or_else(|| AppError::validation("import path is not valid Unicode"))?;
    if char_len(raw) > limits::MAX_IMPORT_PATH_CHARS {
        return Err(AppError::validation("import path is too long"));
    }
    Ok(raw.to_string())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn path_string_buf(path: PathBuf) -> String {
        path.to_string_lossy().into_owned()
    }

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("weivgraph-import-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut file = File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        path
    }

    #[test]
    fn accepts_text_markdown_pdf_and_images_and_records_a_checksum() {
        let cases = [
            (
                "note.txt",
                b"hello".as_slice(),
                ImportType::PlainText,
                "note",
            ),
            ("note.text", b"hello", ImportType::PlainText, "note"),
            ("page.md", b"# Title\n", ImportType::Markdown, "page"),
            ("page.markdown", b"body", ImportType::Markdown, "page"),
            ("doc.PDF", b"%PDF-1.4\n", ImportType::Pdf, "doc"),
            (
                "shot.PNG",
                b"\x89PNG\r\n\x1a\nrest",
                ImportType::Png,
                "shot",
            ),
            (
                "shot.jpg",
                &[0xFF, 0xD8, 0xFF, 0x00],
                ImportType::Jpeg,
                "shot",
            ),
            (
                "shot.jpeg",
                &[0xFF, 0xD8, 0xFF, 0xD9],
                ImportType::Jpeg,
                "shot",
            ),
            (
                "shot.webp",
                b"RIFF\x00\x00\x00\x00WEBP",
                ImportType::Webp,
                "shot",
            ),
        ];
        for (name, bytes, kind, title) in cases {
            let path = temp_file(name, bytes);
            let classified = read_classified(&path_string_buf(path.clone())).unwrap();
            assert_eq!(classified.import_type, kind, "{name}");
            assert_eq!(classified.import_type.source_kind(), kind.source_kind());
            assert_eq!(classified.title, title, "{name}");
            assert_eq!(classified.checksum, sha256_hex(bytes), "{name}");
            assert_eq!(classified.checksum.len(), 64);
            assert_eq!(classified.bytes, bytes);
            assert!(
                classified.raw_uri.ends_with(name)
                    || classified.raw_uri.ends_with(&name.to_ascii_lowercase())
                    || classified.raw_uri.contains(title)
            );
            let _ = std::fs::remove_dir_all(path.parent().unwrap());
        }
    }

    #[test]
    fn rejects_the_wrong_type_a_relative_path_and_an_oversize_file() {
        let png = temp_file("notes.txt", b"\x89PNG\r\n\x1a\n");
        let mismatch = read_classified(&path_string_buf(png.clone())).unwrap_err();
        assert_eq!(mismatch.code, crate::error::AppErrorCode::Validation);
        assert!(mismatch.message.contains("do not match"));

        let docx = temp_file("paper.docx", b"PK");
        let unsupported = read_classified(&path_string_buf(docx.clone())).unwrap_err();
        assert!(unsupported.message.contains("unsupported import type"));

        let relative = read_classified("notes.txt").unwrap_err();
        assert!(relative.message.contains("absolute"));

        let huge = temp_file("big.txt", b"");
        let file = OpenOptions::new().write(true).open(&huge).unwrap();
        file.set_len(limits::MAX_IMPORT_FILE_BYTES as u64 + 1)
            .unwrap();
        let oversize = read_classified(&path_string_buf(huge.clone())).unwrap_err();
        assert!(oversize.message.contains("exceeds"));
        assert!(oversize
            .message
            .contains(&limits::MAX_IMPORT_FILE_BYTES.to_string()));

        let _ = std::fs::remove_dir_all(png.parent().unwrap());
        let _ = std::fs::remove_dir_all(docx.parent().unwrap());
        let _ = std::fs::remove_dir_all(huge.parent().unwrap());
    }

    use std::fs::OpenOptions;
}
