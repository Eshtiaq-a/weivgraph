//! NVIDIA NIM is the only production adapter. Tests pass a fake HTTP client.
//! Callers still import `GeminiProvider` until the rename commit.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::http::{redact, HttpClient, HttpRequest, HttpResponse, UreqClient};
use super::parse::{parse_model_graph, AiGraphResponse};
use super::prompt::{graph_prompt, repair_prompt};
use crate::error::AppError;
use crate::limits::{self, char_len};

pub const PROVIDER_ID: &str = "nim";
pub const DEFAULT_BASE_URL: &str = "https://integrate.api.nvidia.com/v1";
/// Strong hosted text model for graph JSON. Change with `DEFAULT_TEXT_MODEL` in `src/contracts/ai.ts`.
pub const DEFAULT_TEXT_MODEL: &str = "nvidia/nemotron-3-super-120b-a12b";
/// Vision-language model. Image analyze is not wired yet; settings can still store this id.
pub const DEFAULT_VISION_MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";

/// Temporary names so existing call sites compile. They point at NIM, not Gemini.
pub type GeminiProvider = NimProvider;
pub const DEFAULT_GEMINI_MODEL: &str = DEFAULT_TEXT_MODEL;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NimConfig {
    pub base_url: String,
    pub text_model: String,
    pub vision_model: String,
}

impl Default for NimConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            text_model: DEFAULT_TEXT_MODEL.to_string(),
            vision_model: DEFAULT_VISION_MODEL.to_string(),
        }
    }
}

pub trait AiProvider: Send + Sync {
    fn text_model(&self) -> String {
        DEFAULT_TEXT_MODEL.to_string()
    }
    fn test_connection(&self, api_key: &str) -> Result<(), AppError>;
    fn propose_graph(&self, api_key: &str, source_text: &str) -> Result<AiGraphResponse, AppError>;
}

pub struct NimProvider {
    http: Box<dyn HttpClient>,
    config: Mutex<NimConfig>,
}

impl NimProvider {
    pub fn new(http: Box<dyn HttpClient>) -> Self {
        Self::with_config(http, NimConfig::default())
    }

    pub fn with_config(http: Box<dyn HttpClient>, config: NimConfig) -> Self {
        Self {
            http,
            config: Mutex::new(config),
        }
    }

    pub fn config(&self) -> NimConfig {
        self.lock_config().clone()
    }

    #[allow(dead_code)]
    pub fn set_config(&self, config: NimConfig) {
        *self.lock_config() = config;
    }

    fn lock_config(&self) -> std::sync::MutexGuard<'_, NimConfig> {
        self.config
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub fn production_provider() -> NimProvider {
    NimProvider::new(Box::new(UreqClient::new()))
}

impl AiProvider for NimProvider {
    fn text_model(&self) -> String {
        self.config().text_model
    }

    fn test_connection(&self, api_key: &str) -> Result<(), AppError> {
        require_key(api_key)?;
        let base = self.config().base_url;
        let response = self.execute(
            api_key,
            HttpRequest {
                method: "GET",
                url: endpoint(&base, "models"),
                api_key: api_key.to_string(),
                body: None,
            },
        )?;
        if let Some(err) = status_error(response.status) {
            return Err(err);
        }
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|_| AppError::provider("NIM model list was not JSON"))?;
        let listed = value.get("data").and_then(Value::as_array).is_some()
            || value.get("object").and_then(Value::as_str) == Some("list");
        if !listed {
            return Err(AppError::provider("NIM model list was not recognized"));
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

impl NimProvider {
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
            Step::Repairable { reason, .. } => return Err(failed_after_repair(&reason, api_key)),
        };
        parse_model_graph(&text).map_err(|err| failed_after_repair(&err.message, api_key))
    }

    fn complete(&self, api_key: &str, prompt: &str) -> Result<Step, AppError> {
        let config = self.config();
        let body = json!({
            "model": config.text_model,
            "messages": [{ "role": "user", "content": prompt }],
            "temperature": 0.2,
            "max_tokens": 8192,
            "stream": false,
            "response_format": { "type": "json_object" },
            "guided_json": graph_json_schema()
        });
        let response = self.execute(
            api_key,
            HttpRequest {
                method: "POST",
                url: endpoint(&config.base_url, "chat/completions"),
                api_key: api_key.to_string(),
                body: Some(body.to_string().into_bytes()),
            },
        )?;
        if let Some(err) = status_error(response.status) {
            return Err(err);
        }
        classify_completion(&response.body)
    }
}

pub fn endpoint(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn graph_json_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "nodes": { "type": "array" },
            "edges": { "type": "array" },
            "removedNodeIds": { "type": "array" },
            "removedEdgeIds": { "type": "array" },
            "notes": { "type": ["string", "null"] }
        },
        "required": ["nodes", "edges"]
    })
}

enum Step {
    Text(String),
    Repairable { rejected: String, reason: String },
}

fn classify_completion(body: &str) -> Result<Step, AppError> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "NIM response was not JSON".to_string(),
        });
    };
    let Some(message) = value.pointer("/choices/0/message") else {
        return Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "NIM returned no message content".to_string(),
        });
    };
    if message.get("refusal").and_then(Value::as_str).is_some() {
        return Err(AppError::provider("NIM declined to generate a graph"));
    }
    match message.get("content") {
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(Step::Text(text.clone())),
        Some(Value::Array(parts)) => {
            let mut text = String::new();
            for part in parts {
                if let Some(piece) = part.get("text").and_then(Value::as_str) {
                    text.push_str(piece);
                }
            }
            if text.trim().is_empty() {
                Ok(Step::Repairable {
                    rejected: body.to_string(),
                    reason: "NIM returned no message content".to_string(),
                })
            } else {
                Ok(Step::Text(text))
            }
        }
        _ => Ok(Step::Repairable {
            rejected: body.to_string(),
            reason: "NIM returned no message content".to_string(),
        }),
    }
}

fn failed_after_repair(reason: &str, api_key: &str) -> AppError {
    AppError::validation(redact(
        &format!("NIM returned a graph that failed validation after one repair attempt: {reason}"),
        api_key,
        500,
    ))
}

fn require_key(api_key: &str) -> Result<(), AppError> {
    if api_key.trim().is_empty() {
        Err(AppError::unconfigured(
            "NVIDIA NIM API key is not configured",
        ))
    } else {
        Ok(())
    }
}

fn status_error(status: u16) -> Option<AppError> {
    match status {
        200..=299 => None,
        401 | 403 => Some(AppError::unauthorized("NIM rejected the API key")),
        429 => Some(AppError::provider("NIM rate limit exceeded")),
        _ => Some(AppError::provider(format!(
            "NIM request failed (status {status})"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const FAKE_KEY: &str = "nvapi-test-key-not-real";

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
                "choices": [{
                    "message": { "role": "assistant", "content": text },
                    "finish_reason": "stop"
                }]
            })
            .to_string(),
        }
    }

    fn provider(
        responses: Vec<Result<HttpResponse, AppError>>,
    ) -> (NimProvider, std::sync::Arc<ScriptedHttp>) {
        let http = std::sync::Arc::new(ScriptedHttp::new(responses));
        let provider = NimProvider::new(Box::new(http.clone()));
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
        assert!(!call.body.contains("openai"));
    }

    #[test]
    fn connection_test_lists_models_on_the_hosted_base_url() {
        let body = json!({
            "object": "list",
            "data": [{ "id": DEFAULT_TEXT_MODEL }]
        })
        .to_string();
        let (provider, http) = provider(vec![Ok(HttpResponse { status: 200, body })]);
        provider.test_connection(FAKE_KEY).unwrap();
        let calls = http.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "GET");
        assert_eq!(calls[0].url, "https://integrate.api.nvidia.com/v1/models");
        assert_key_stayed_out(&calls[0]);
        assert_eq!(PROVIDER_ID, "nim");
    }

    #[test]
    fn connection_test_uses_a_configured_base_url() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(HttpResponse {
            status: 200,
            body: json!({"object": "list", "data": []}).to_string(),
        })]));
        let provider = NimProvider::with_config(
            Box::new(http.clone()),
            NimConfig {
                base_url: "http://127.0.0.1:8000/v1/".to_string(),
                text_model: "local/text".to_string(),
                vision_model: "local/vision".to_string(),
            },
        );
        provider.test_connection(FAKE_KEY).unwrap();
        assert_eq!(http.calls()[0].url, "http://127.0.0.1:8000/v1/models");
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
    fn propose_graph_parses_a_chat_completion() {
        let (provider, http) = provider(vec![Ok(envelope(&fixture()))]);
        let graph = provider
            .propose_graph(FAKE_KEY, "Chlorophyll captures light.")
            .unwrap();
        assert_eq!(graph.nodes.len(), 2);
        let calls = http.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "POST");
        assert!(calls[0].url.ends_with("/v1/chat/completions"));
        assert!(calls[0].body.contains(DEFAULT_TEXT_MODEL));
        assert!(calls[0].body.contains("guided_json"));
        assert!(calls[0].body.contains("response_format"));
        assert!(calls[0].body.contains("Chlorophyll captures light."));
        assert_key_stayed_out(&calls[0]);
    }

    #[test]
    fn one_repair_then_a_valid_graph() {
        let invalid = envelope("```json\n{\"nodes\":[],\"position\":1}\n```");
        let valid = envelope(&fixture());
        let (provider, http) = provider(vec![Ok(invalid), Ok(valid)]);
        let graph = provider.propose_graph(FAKE_KEY, "Photosynthesis.").unwrap();
        assert_eq!(graph.edges[0].relation, "parent_of");
        assert_eq!(http.calls().len(), 2);
        assert!(
            http.calls()[1].body.contains("Rejected") || http.calls()[1].body.contains("rejected")
        );
        assert_key_stayed_out(&http.calls()[0]);
    }

    #[test]
    fn second_invalid_response_is_a_validation_error() {
        let (provider, http) = provider(vec![Ok(envelope("not json")), Ok(envelope("not json"))]);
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
        assert!(provider.propose_graph(FAKE_KEY, "").is_err());
        let huge = "a".repeat(limits::MAX_ANALYZE_CONTEXT_CHARS + 1);
        let err = provider.propose_graph(FAKE_KEY, &huge).unwrap_err();
        assert!(err.message.contains("100000"));
        assert!(http.calls().is_empty());
        assert_eq!(
            provider.propose_graph("   ", "hello").unwrap_err().code,
            crate::error::AppErrorCode::Unconfigured
        );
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
    fn a_refusal_does_not_repair() {
        let blocked = HttpResponse {
            status: 200,
            body: json!({
                "choices": [{
                    "message": { "role": "assistant", "content": null, "refusal": "no" }
                }]
            })
            .to_string(),
        };
        let (provider, http) = provider(vec![Ok(blocked)]);
        let err = provider
            .propose_graph(FAKE_KEY, "Photosynthesis.")
            .unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Provider);
        assert!(err.message.contains("declined"));
        assert_eq!(http.calls().len(), 1);
    }

    #[test]
    fn production_provider_uses_the_hosted_defaults() {
        let provider = super::super::production_provider();
        let config = provider.config();
        assert_eq!(config.base_url, DEFAULT_BASE_URL);
        assert_eq!(config.text_model, DEFAULT_TEXT_MODEL);
        assert_eq!(provider.text_model(), DEFAULT_TEXT_MODEL);
        assert_eq!(config.vision_model, DEFAULT_VISION_MODEL);
    }
}
