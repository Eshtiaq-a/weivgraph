//! One image, one provider call, then at most one text repair.
//! The returned nodes carry the imported source id.

use base64::Engine;

use super::http::redact;
use super::parse::{parse_model_graph, AiGraphResponse};
use super::prompt::{image_graph_prompt, repair_prompt};
use super::repair::{failed_after_repair, ModelStep};
use crate::db::ids::check_uuid;
use crate::error::AppError;
use crate::limits;

pub fn propose_image(
    api_key: &str,
    source_id: &str,
    provider_name: &str,
    mime: &str,
    bytes: &[u8],
    first: impl FnOnce(&str) -> Result<ModelStep, AppError>,
    mut repair: impl FnMut(&str) -> Result<ModelStep, AppError>,
) -> Result<AiGraphResponse, AppError> {
    if api_key.trim().is_empty() {
        return Err(AppError::unconfigured(format!(
            "{provider_name} API key is not configured"
        )));
    }
    check_uuid(source_id, "sourceId")?;
    validate_image(mime, bytes)?;
    let prompt = redact(&image_graph_prompt(source_id), api_key, usize::MAX);
    let (rejected, reason) = match first(&prompt)? {
        ModelStep::Text(text) => match parse_model_graph(&text) {
            Ok(mut graph) => {
                stamp_source(&mut graph, source_id);
                return Ok(graph);
            }
            Err(err) => (text, err.message),
        },
        ModelStep::Repairable { rejected, reason } => (rejected, reason),
    };
    let repair_text = repair_prompt(
        &redact(&rejected, api_key, 4_000),
        &redact(&reason, api_key, 400),
    );
    let text = match repair(&repair_text)? {
        ModelStep::Text(text) => text,
        ModelStep::Repairable { reason, .. } => {
            return Err(failed_after_repair(provider_name, &reason, api_key));
        }
    };
    let mut graph = parse_model_graph(&text)
        .map_err(|err| failed_after_repair(provider_name, &err.message, api_key))?;
    stamp_source(&mut graph, source_id);
    Ok(graph)
}

pub fn validate_image(mime: &str, bytes: &[u8]) -> Result<(), AppError> {
    if bytes.is_empty() {
        return Err(AppError::validation("image is empty"));
    }
    if bytes.len() > limits::MAX_IMPORT_FILE_BYTES {
        return Err(AppError::validation(format!(
            "import file exceeds {} bytes",
            limits::MAX_IMPORT_FILE_BYTES
        )));
    }
    let matches = match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/webp" => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        _ => false,
    };
    if !matches {
        return Err(AppError::validation("file contents do not match the type"));
    }
    Ok(())
}

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

fn stamp_source(graph: &mut AiGraphResponse, source_id: &str) {
    for node in &mut graph.nodes {
        node.source_ids = vec![source_id.to_string()];
    }
}
