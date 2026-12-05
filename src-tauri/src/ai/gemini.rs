//! `GeminiProvider` is the only production adapter. Tests pass a fake HTTP client.

use serde_json::{json, Value};

use super::http::{redact, HttpClient, HttpRequest, HttpResponse, UreqClient};
use super::parse::{parse_model_graph, AiGraphResponse};
use super::prompt::{graph_prompt, repair_prompt};
use crate::error::AppError;
use crate::limits::{self, char_len};

/// Pinned with `DEFAULT_GEMINI_MODEL` in `src/contracts/ai.ts`. Change both together.
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
pub const PROVIDER_ID: &str = "gemini";

const API_ROOT: &str = "https://generativelanguage.googleapis.com/v1beta/models";

pub trait AiProvider: Send + Sync {
    fn test_connection(&self, api_key: &str) -> Result<(), AppError>;
    fn propose_graph(&self, api_key: &str, source_text: &str) -> Result<AiGraphResponse, AppError>;
}

pub struct GeminiProvider {
    http: Box<dyn HttpClient>,
    model: &'static str,
}

impl GeminiProvider {
    pub fn new(http: Box<dyn HttpClient>) -> Self {
        Self {
            http,
            model: DEFAULT_GEMINI_MODEL,
        }
    }
}

pub fn production_provider() -> GeminiProvider {
    GeminiProvider::new(Box::new(UreqClient::new()))
}

impl AiProvider for GeminiProvider {
    fn test_connection(&self, api_key: &str) -> Result<(), AppError> {
        require_key(api_key)?;
        let response = self.execute(
            api_key,
            HttpRequest {
                method: "GET",
                url: format!("{API_ROOT}/{}", self.model),
                api_key: api_key.to_string(),
                body: None,
            },
        )?;
        if let Some(err) = status_error(response.status) {
            return Err(err);
        }
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|_| AppError::provider("Gemini model lookup did not return JSON"))?;
        let expected = format!("models/{}", self.model);
        let name = value.get("name").and_then(Value::as_str).unwrap_or("");
        if name != expected {
            return Err(AppError::provider(format!(
                "Gemini model {} was not available",
                self.model
            )));
        }
        Ok(())
    }

    fn propose_graph(&self, api_key: &str, source_text: &str) -> Result<AiGraphResponse, AppError> {
        require_key(api_key)?;
        if source_text.trim().is_empty() {
            return Err(AppError::validation("Source text is empty"));
        }
        if char_len(source_text) > limits::MAX_ANALYZE_CONTEXT_CHARS {
            return Err(AppError::validation(format!(
                "Analyze context exceeds {} characters",
                limits::MAX_ANALYZE_CONTEXT_CHARS
            )));
        }

        let prompt = redact(&graph_prompt(source_text), api_key, usize::MAX);
        match self.complete(api_key, &prompt)? {
            Step::Text(text) => match parse_model_graph(&text) {
                Ok(graph) => Ok(graph),
                Err(err) => self.repair(api_key, &text, &err.message),
            },
            Step::Repairable { rejected, reason } => self.repair(api_key, &rejected, &reason),
        }
    }
}

impl GeminiProvider {
    fn execute(&self, api_key: &str, request: HttpRequest) -> Result<HttpResponse, AppError> {
        self.http
            .execute(&request)
            .map_err(|err| AppError::new(err.code, redact(&err.message, api_key, 500)))
    }

    fn repair(
        &self,
        api_key: &str,
        rejected: &str,
        reason: &str,
    ) -> Result<AiGraphResponse, AppError> {
        let rejected = redact(rejected, api_key, 4_000);
        let reason = redact(reason, api_key, 400);
        let prompt = repair_prompt(&rejected, &reason);
        let step = self.complete(api_key, &prompt)?;
        let text = match step {
            Step::Text(text) => text,
            Step::Repairable { reason, .. } => {
                return Err(failed_after_repair(&reason, api_key));
            }
        };
        parse_model_graph(&text).map_err(|err| failed_after_repair(&err.message, api_key))
    }

    fn complete(&self, api_key: &str, prompt: &str) -> Result<Step, AppError> {
        let body = json!({
            "contents": [{
                "role": "user",
                "parts": [{ "text": prompt }]
            }],
            "generationConfig": {
                "temperature": 0.2,
                "responseMimeType": "application/json"
            }
        });
        let response = self.execute(
            api_key,
            HttpRequest {
                method: "POST",
                url: format!("{API_ROOT}/{}:generateContent", self.model),
                api_key: api_key.to_string(),
                body: Some(body.to_string().into_bytes()),
            },
        )?;
        if let Some(err) = status_error(response.status) {
            return Err(err);
        }
        classify_candidate(&response.body)
    }
}

enum Step {
    Text(String),
    Repairable { rejected: String, reason: String },
}

fn classify_candidate(body: &str) -> Result<Step, AppError> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "Gemini response was not JSON".to_string(),
        });
    };
    if value
        .get("promptFeedback")
        .and_then(|feedback| feedback.get("blockReason"))
        .is_some()
    {
        return Err(AppError::provider("Gemini declined to generate a graph"));
    }
    let Some(parts) = value
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
    else {
        return Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "Gemini returned no candidate text".to_string(),
        });
    };
    let mut text = String::new();
    for part in parts {
        if let Some(piece) = part.get("text").and_then(Value::as_str) {
            text.push_str(piece);
        }
    }
    if text.trim().is_empty() {
        return Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "Gemini returned no candidate text".to_string(),
        });
    }
    Ok(Step::Text(text))
}

fn failed_after_repair(reason: &str, api_key: &str) -> AppError {
    AppError::validation(redact(
        &format!(
            "Gemini returned a graph that failed validation after one repair attempt: {reason}"
        ),
        api_key,
        500,
    ))
}

fn require_key(api_key: &str) -> Result<(), AppError> {
    if api_key.trim().is_empty() {
        Err(AppError::unconfigured("Gemini API key is not configured"))
    } else {
        Ok(())
    }
}

fn status_error(status: u16) -> Option<AppError> {
    match status {
        200..=299 => None,
        401 | 403 => Some(AppError::unauthorized("Gemini rejected the API key")),
        429 => Some(AppError::provider("Gemini rate limit exceeded")),
        _ => Some(AppError::provider(format!(
            "Gemini request failed (status {status})"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    struct Recorded {
        method: &'static str,
        url: String,
        body: String,
        key_in_url: bool,
        key_in_body: bool,
        sent_key_header: bool,
    }

    struct ScriptedHttp {
        responses: Mutex<Vec<Result<HttpResponse, AppError>>>,
        calls: Mutex<Vec<Recorded>>,
    }

    impl ScriptedHttp {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: Mutex::new(responses),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<Recorded> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl HttpClient for ScriptedHttp {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            let body = request
                .body
                .as_ref()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default();
            self.calls.lock().unwrap().push(Recorded {
                method: request.method,
                url: request.url.clone(),
                body: body.clone(),
                key_in_url: !request.api_key.is_empty() && request.url.contains(&request.api_key),
                key_in_body: !request.api_key.is_empty() && body.contains(&request.api_key),
                sent_key_header: request.api_key == FAKE_KEY,
            });
            self.responses.lock().unwrap().pop().unwrap_or_else(|| {
                Err(AppError::network(
                    "fake HTTP client has no scripted response",
                ))
            })
        }
    }

    impl Clone for Recorded {
        fn clone(&self) -> Self {
            Self {
                method: self.method,
                url: self.url.clone(),
                body: self.body.clone(),
                key_in_url: self.key_in_url,
                key_in_body: self.key_in_body,
                sent_key_header: self.sent_key_header,
            }
        }
    }

    fn fixture() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .expect("fixture")
    }

    fn envelope(text: &str) -> HttpResponse {
        HttpResponse {
            status: 200,
            body: json!({
                "candidates": [{
                    "content": { "parts": [{ "text": text }] }
                }]
            })
            .to_string(),
        }
    }

    fn provider(
        responses: Vec<Result<HttpResponse, AppError>>,
    ) -> (GeminiProvider, std::sync::Arc<ScriptedHttp>) {
        let http = std::sync::Arc::new(ScriptedHttp::new(responses));
        let provider = GeminiProvider::new(Box::new(http.clone()));
        (provider, http)
    }

    impl HttpClient for std::sync::Arc<ScriptedHttp> {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            (**self).execute(request)
        }
    }

    fn assert_key_stayed_out(call: &Recorded) {
        assert!(!call.key_in_url);
        assert!(!call.key_in_body);
        assert!(call.sent_key_header);
        assert!(!call.url.contains(FAKE_KEY));
        assert!(!call.body.contains(FAKE_KEY));
    }

    #[test]
    fn connection_test_accepts_the_pinned_model() {
        let body = json!({ "name": "models/gemini-2.5-flash" }).to_string();
        let (provider, http) = provider(vec![Ok(HttpResponse { status: 200, body })]);
        provider.test_connection(FAKE_KEY).unwrap();
        let calls = http.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "GET");
        assert_eq!(
            calls[0].url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash"
        );
        assert_key_stayed_out(&calls[0]);
        assert_eq!(DEFAULT_GEMINI_MODEL, "gemini-2.5-flash");
        assert_eq!(PROVIDER_ID, "gemini");
    }

    #[test]
    fn connection_test_rejects_an_unauthorized_key_without_echoing_it() {
        let (provider, http) = provider(vec![Ok(HttpResponse {
            status: 401,
            body: format!("key {FAKE_KEY} invalid"),
        })]);
        let err = provider.test_connection(FAKE_KEY).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Unauthorized);
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
        assert_eq!(http.calls().len(), 1);
    }

    #[test]
    fn connection_test_redacts_the_key_from_a_transport_error() {
        let (provider, _) = provider(vec![Err(AppError::network(format!(
            "dns failed for {FAKE_KEY}"
        )))]);
        let err = provider.test_connection(FAKE_KEY).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Network);
        assert!(err.message.contains("[redacted]"));
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
    }

    #[test]
    fn propose_graph_parses_a_fake_candidate() {
        let (provider, http) = provider(vec![Ok(envelope(&fixture()))]);
        let graph = provider
            .propose_graph(FAKE_KEY, "Chlorophyll captures light.")
            .unwrap();
        assert_eq!(graph.nodes.len(), 2);
        let calls = http.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "POST");
        assert!(calls[0].url.ends_with("/gemini-2.5-flash:generateContent"));
        assert!(calls[0].body.contains("application/json"));
        assert!(calls[0].body.contains("Chlorophyll captures light."));
        assert!(calls[0].body.contains("Do not include position"));
        assert_key_stayed_out(&calls[0]);
    }

    #[test]
    fn one_repair_then_a_valid_graph() {
        let invalid = envelope("```json\n{\"nodes\":[],\"position\":1}\n```");
        let valid = envelope(&fixture());
        let (provider, http) = provider(vec![Ok(invalid), Ok(valid)]);
        let graph = provider.propose_graph(FAKE_KEY, "Photosynthesis.").unwrap();
        assert_eq!(graph.edges[0].relation, "parent_of");
        let calls = http.calls();
        assert_eq!(calls.len(), 2);
        assert!(
            calls[1].body.contains("one")
                || calls[1].body.contains("rejected")
                || calls[1].body.contains("Rejected")
        );
        assert!(calls[1].body.contains("position") || calls[1].body.contains("invalid graph JSON"));
        assert_key_stayed_out(&calls[0]);
        assert_key_stayed_out(&calls[1]);
    }

    #[test]
    fn second_invalid_response_is_a_validation_error() {
        let bad = || Ok(envelope("not json"));
        let (provider, http) = provider(vec![bad(), bad()]);
        let err = provider
            .propose_graph(FAKE_KEY, "Photosynthesis.")
            .unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        assert!(err.message.contains("one repair attempt"));
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
        assert_eq!(http.calls().len(), 2);
    }

    #[test]
    fn http_401_does_not_repair() {
        let (provider, http) = provider(vec![Ok(HttpResponse {
            status: 401,
            body: "nope".to_string(),
        })]);
        let err = provider
            .propose_graph(FAKE_KEY, "Photosynthesis.")
            .unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Unauthorized);
        assert_eq!(http.calls().len(), 1);
    }

    #[test]
    fn oversize_and_empty_text_do_not_call_http() {
        let (provider, http) = provider(vec![]);
        let err = provider.propose_graph(FAKE_KEY, "").unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        let huge = "a".repeat(limits::MAX_ANALYZE_CONTEXT_CHARS + 1);
        let err = provider.propose_graph(FAKE_KEY, &huge).unwrap_err();
        assert!(err.message.contains("100000"));
        assert!(http.calls().is_empty());
        let err = provider.propose_graph("   ", "hello").unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Unconfigured);
    }

    #[test]
    fn source_text_cannot_carry_the_api_key_into_the_request() {
        let (provider, http) = provider(vec![Ok(envelope(&fixture()))]);
        provider
            .propose_graph(FAKE_KEY, &format!("note {FAKE_KEY}"))
            .unwrap();
        assert!(!http.calls()[0].body.contains(FAKE_KEY));
        assert!(http.calls()[0].body.contains("[redacted]"));
    }

    #[test]
    fn production_provider_constructs_without_a_request() {
        let _provider = super::super::production_provider();
    }

    #[test]
    fn a_safety_block_does_not_repair() {
        let blocked = HttpResponse {
            status: 200,
            body: json!({ "promptFeedback": { "blockReason": "SAFETY" } }).to_string(),
        };
        let (provider, http) = provider(vec![Ok(blocked)]);
        let err = provider
            .propose_graph(FAKE_KEY, "Photosynthesis.")
            .unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Provider);
        assert!(err.message.contains("declined"));
        assert_eq!(http.calls().len(), 1);
    }
}
