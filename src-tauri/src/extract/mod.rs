//! File ingress for `source_import`. Extractors return text and blocks.
//! They do not call the AI provider. Image bytes stay on disk until a later vision call.

mod classify;
mod pdf;
mod text;

pub(crate) use classify::{read_classified, ClassifiedFile, ImportType};
pub(crate) use pdf::extract_pdf;
pub(crate) use text::extract_document;

#[cfg(test)]
pub(crate) use pdf::sample_pdf;
