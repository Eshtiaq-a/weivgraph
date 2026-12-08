//! File ingress for `source_import`. Extractors return text and blocks.
//! They do not call the AI provider. Image bytes stay on disk until a later vision call.

mod classify;
mod text;

pub(crate) use classify::{read_classified, ClassifiedFile, ImportType};
pub(crate) use text::{chunk_page, extract_document};
