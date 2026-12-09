//! One repair attempt shared by NIM and Gemini. Validation stays in `parse`.

use super::http::redact;
use super::parse::{parse_model_graph, AiGraphResponse};
use super::prompt::{graph_prompt, repair_prompt};
use crate::error::{AppError, AppErrorCode};
use crate::limits::{self, char_len};

pub enum ModelStep {
    Text(String),
    Repairable { rejected: String, reason: String },
}

/// Send the default graph prompt for `source_text`, validate, and repair once if needed.
pub fn propose_with_one_repair(
    api_key: &str,
    source_text: &str,
    provider_name: &str,
    complete: impl FnMut(&str) -> Result<ModelStep, AppError>,
) -> Result<AiGraphResponse, AppError> {
    if api_key.trim().is_empty() {
        return Err(AppError::unconfigured(format!(
            "{provider_name} API key is not configured"
        )));
    }
    if source_text.trim().is_empty() {
        return Err(AppError::validation("Source text is empty"));
    }
    if char_len(source_text) > limits::MAX_ANALYZE_CONTEXT_CHARS {
        return Err(AppError::validation(format!(
            "Analyze context exceeds {} characters",
            limits::MAX_ANALYZE_CONTEXT_CHARS
        )));
    }
    let prompt = graph_prompt(source_text);
    propose_prompt_with_one_repair(api_key, &prompt, provider_name, complete)
}

/// Send a pre-built JSON graph prompt, validate, and on invalid output try once more.
pub fn propose_prompt_with_one_repair(
    api_key: &str,
    raw_prompt: &str,
    provider_name: &str,
    mut complete: impl FnMut(&str) -> Result<ModelStep, AppError>,
) -> Result<AiGraphResponse, AppError> {
    if api_key.trim().is_empty() {
        return Err(AppError::unconfigured(format!(
            "{provider_name} API key is not configured"
        )));
    }
    if raw_prompt.trim().is_empty() {
        return Err(AppError::validation("Prompt is empty"));
    }

    let prompt = redact(raw_prompt, api_key, usize::MAX);
    let first = match complete(&prompt)? {
        ModelStep::Text(text) => match parse_model_graph(&text) {
            Ok(graph) => return Ok(graph),
            Err(err) => (text, err.message),
        },
        ModelStep::Repairable { rejected, reason } => (rejected, reason),
    };

    let repair = repair_prompt(
        &redact(&first.0, api_key, 4_000),
        &redact(&first.1, api_key, 400),
    );
    let second = complete(&repair)?;
    let text = match second {
        ModelStep::Text(text) => text,
        ModelStep::Repairable { reason, .. } => {
            return Err(failed_after_repair(provider_name, &reason, api_key));
        }
    };
    parse_model_graph(&text)
        .map_err(|err| failed_after_repair(provider_name, &err.message, api_key))
}

pub fn failed_after_repair(provider_name: &str, reason: &str, api_key: &str) -> AppError {
    AppError::validation(redact(
        &format!(
            "{provider_name} returned a graph that failed validation after one repair attempt: {reason}"
        ),
        api_key,
        500,
    ))
}

/// Network, HTTP 5xx, rate limit, or a failed repair may try the other provider.
/// Cancellation never does.
pub fn fallback_eligible(err: &AppError) -> bool {
    match err.code {
        AppErrorCode::Cancelled => false,
        AppErrorCode::Network => true,
        AppErrorCode::Validation => err.message.contains("one repair attempt"),
        AppErrorCode::Provider => {
            let message = err.message.to_ascii_lowercase();
            message.contains("rate limit")
                || message.contains("status 5")
                || message.contains("status 404")
                || message.contains("status 422")
                || message.contains("status 400")
                || message.contains("empty text")
        }
        _ => false,
    }
}

pub fn status_error(provider_name: &str, status: u16) -> Option<AppError> {
    match status {
        200..=299 => None,
        401 | 403 => Some(AppError::unauthorized(format!(
            "{provider_name} rejected the API key"
        ))),
        429 => Some(AppError::provider(format!(
            "{provider_name} rate limit exceeded"
        ))),
        500..=599 => Some(AppError::provider(format!(
            "{provider_name} request failed (status {status})"
        ))),
        _ => Some(AppError::provider(format!(
            "{provider_name} request failed (status {status})"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_skips_cancel_and_auth_and_allows_outage() {
        assert!(!fallback_eligible(&AppError::new(
            AppErrorCode::Cancelled,
            "stopped"
        )));
        assert!(!fallback_eligible(&AppError::unauthorized("no")));
        assert!(!fallback_eligible(&AppError::validation(
            "Source text is empty"
        )));
        assert!(fallback_eligible(&AppError::network("offline")));
        assert!(fallback_eligible(&AppError::provider(
            "NIM rate limit exceeded"
        )));
        assert!(fallback_eligible(&AppError::provider(
            "NIM request failed (status 503)"
        )));
        assert!(fallback_eligible(&AppError::provider(
            "NIM request failed (status 404)"
        )));
        assert!(fallback_eligible(&AppError::provider(
            "NIM request failed (status 422)"
        )));
        assert!(fallback_eligible(&AppError::provider(
            "NIM request failed (status 400)"
        )));
        assert!(fallback_eligible(&AppError::validation(
            "NIM returned a graph that failed validation after one repair attempt: bad"
        )));
        assert!(status_error("NIM", 503)
            .unwrap()
            .message
            .contains("status 503"));
        assert!(status_error("NIM", 200).is_none());
    }

    #[test]
    fn one_repair_accepts_the_second_json() {
        let fixture = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .unwrap();
        let mut calls = 0;
        let graph =
            propose_with_one_repair("nvapi-test-key-not-real", "Plants.", "NIM", |prompt| {
                calls += 1;
                assert!(!prompt.contains("nvapi-test-key-not-real"));
                if calls == 1 {
                    Ok(ModelStep::Repairable {
                        rejected: "not json".to_string(),
                        reason: "bad json".to_string(),
                    })
                } else {
                    Ok(ModelStep::Text(fixture.clone()))
                }
            })
            .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(graph.nodes.len(), 2);
    }
}
