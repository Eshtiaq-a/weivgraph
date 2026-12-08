//! NVIDIA NIM provider. Bearer auth, OpenAI-compatible `/v1/chat/completions`.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::gemini::AiProvider;
#[cfg(test)]
use super::http::HttpResponse;
use super::http::{redact, HttpClient, HttpRequest, UreqClient};
use super::parse::AiGraphResponse;
use super::repair::{
    propose_prompt_with_one_repair, propose_with_one_repair, status_error, ModelStep,
};
use crate::error::AppError;

#[allow(dead_code)]
pub const PROVIDER_ID: &str = "nim";
pub const DEFAULT_BASE_URL: &str = "https://integrate.api.nvidia.com/v1";
pub const DEFAULT_TEXT_MODEL: &str = "nvidia/nemotron-3-super-120b-a12b";
pub const DEFAULT_VISION_MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";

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
        self.lock().clone()
    }

    pub fn set_config(&self, config: NimConfig) {
        *self.lock() = config;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, NimConfig> {
        self.config.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn production() -> Self {
        Self::new(Box::new(UreqClient::new()))
    }
}

impl AiProvider for NimProvider {
    fn id(&self) -> &'static str {
        PROVIDER_ID
    }

    fn text_model(&self) -> String {
        self.config().text_model
    }

    fn vision_model(&self) -> String {
        self.config().vision_model
    }

    fn test_connection(&self, api_key: &str) -> Result<(), AppError> {
        let base = self.config().base_url;
        let response = self.http.execute(&HttpRequest {
            method: "GET",
            url: endpoint(&base, "models"),
            api_key: api_key.to_string(),
            body: None,
        })?;
        if let Some(err) = status_error("NIM", response.status) {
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
        propose_with_one_repair(api_key, source_text, "NIM", |prompt| {
            self.complete(api_key, prompt)
        })
    }

    fn propose_graph_with_prompt(
        &self,
        api_key: &str,
        prompt: &str,
    ) -> Result<AiGraphResponse, AppError> {
        propose_prompt_with_one_repair(api_key, prompt, "NIM", |step_prompt| {
            self.complete(api_key, step_prompt)
        })
    }

    fn propose_graph_from_image(
        &self,
        api_key: &str,
        source_id: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<AiGraphResponse, AppError> {
        super::image::propose_image(
            api_key,
            source_id,
            "NIM",
            mime,
            bytes,
            |prompt| self.complete_vision(api_key, prompt, mime, bytes),
            |prompt| self.complete(api_key, prompt),
        )
    }

    fn complete_text(&self, api_key: &str, prompt: &str) -> Result<String, AppError> {
        if api_key.trim().is_empty() {
            return Err(AppError::unconfigured("NIM API key is not configured"));
        }
        if prompt.trim().is_empty() {
            return Err(AppError::validation("Prompt is empty"));
        }
        let safe_prompt = redact(prompt, api_key, usize::MAX);
        let config = self.config();
        let body = json!({
            "model": config.text_model,
            "messages": [{ "role": "user", "content": safe_prompt }],
            "temperature": 0.3,
            "max_tokens": 4096,
            "stream": false
        });
        let response = self
            .http
            .execute(&HttpRequest {
                method: "POST",
                url: endpoint(&config.base_url, "chat/completions"),
                api_key: api_key.to_string(),
                body: Some(body.to_string().into_bytes()),
            })
            .map_err(|err| AppError::new(err.code, redact(&err.message, api_key, 500)))?;
        if let Some(err) = status_error("NIM", response.status) {
            return Err(err);
        }
        match classify_nim(&response.body)? {
            ModelStep::Text(text) => Ok(text.trim().to_string()),
            ModelStep::Repairable { reason, .. } => Err(AppError::provider(redact(
                &format!("NIM returned empty text: {reason}"),
                api_key,
                500,
            ))),
        }
    }
}

impl NimProvider {
    fn complete(&self, api_key: &str, prompt: &str) -> Result<ModelStep, AppError> {
        let config = self.config();
        let body = json!({
            "model": config.text_model,
            "messages": [{ "role": "user", "content": prompt }],
            "temperature": 0.2,
            "max_tokens": 8192,
            "stream": false,
            "response_format": { "type": "json_object" },
            "guided_json": {
                "type": "object",
                "properties": {
                    "nodes": { "type": "array" },
                    "edges": { "type": "array" },
                    "removedNodeIds": { "type": "array" },
                    "removedEdgeIds": { "type": "array" },
                    "notes": { "type": ["string", "null"] }
                },
                "required": ["nodes", "edges"]
            }
        });
        let response = self.http.execute(&HttpRequest {
            method: "POST",
            url: endpoint(&config.base_url, "chat/completions"),
            api_key: api_key.to_string(),
            body: Some(body.to_string().into_bytes()),
        })?;
        if let Some(err) = status_error("NIM", response.status) {
            return Err(err);
        }
        classify_nim(&response.body)
    }

    fn complete_vision(
        &self,
        api_key: &str,
        prompt: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<ModelStep, AppError> {
        let config = self.config();
        let body = json!({
            "model": config.vision_model,
            "messages": [{
                "role": "user",
                "content": [
                    { "type": "text", "text": prompt },
                    {
                        "type": "image_url",
                        "image_url": { "url": super::image::data_url(mime, bytes) }
                    }
                ]
            }],
            "temperature": 0.2,
            "max_tokens": 8192,
            "stream": false,
            "response_format": { "type": "json_object" },
            "guided_json": {
                "type": "object",
                "properties": {
                    "nodes": { "type": "array" },
                    "edges": { "type": "array" },
                    "removedNodeIds": { "type": "array" },
                    "removedEdgeIds": { "type": "array" },
                    "notes": { "type": ["string", "null"] }
                },
                "required": ["nodes", "edges"]
            }
        });
        let response = self.http.execute(&HttpRequest {
            method: "POST",
            url: endpoint(&config.base_url, "chat/completions"),
            api_key: api_key.to_string(),
            body: Some(body.to_string().into_bytes()),
        })?;
        if let Some(err) = status_error("NIM", response.status) {
            return Err(err);
        }
        classify_nim(&response.body)
    }
}

pub fn endpoint(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn classify_nim(body: &str) -> Result<ModelStep, AppError> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Ok(ModelStep::Repairable {
            rejected: body.to_string(),
            reason: "NIM response was not JSON".to_string(),
        });
    };
    let Some(message) = value.pointer("/choices/0/message") else {
        return Ok(ModelStep::Repairable {
            rejected: body.to_string(),
            reason: "NIM returned no message content".to_string(),
        });
    };
    if message.get("refusal").and_then(Value::as_str).is_some() {
        return Err(AppError::provider("NIM declined to generate a graph"));
    }
    match message.get("content") {
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(ModelStep::Text(text.clone())),
        _ => Ok(ModelStep::Repairable {
            rejected: body.to_string(),
            reason: "NIM returned no message content".to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const FAKE_KEY: &str = "nvapi-test-key-not-real";

    struct ScriptedHttp {
        responses: Mutex<Vec<Result<HttpResponse, AppError>>>,
        calls: Mutex<Vec<(String, String)>>,
    }

    impl ScriptedHttp {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: Mutex::new(responses),
                calls: Mutex::new(Vec::new()),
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
            assert!(!request.url.contains(&request.api_key));
            assert!(!body.contains(&request.api_key));
            self.calls.lock().unwrap().push((request.url.clone(), body));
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
        .unwrap()
    }

    fn envelope(text: &str) -> HttpResponse {
        HttpResponse {
            status: 200,
            body: serde_json::json!({
                "choices": [{
                    "message": { "role": "assistant", "content": text }
                }]
            })
            .to_string(),
        }
    }

    #[test]
    fn chat_completion_returns_a_graph() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(envelope(&fixture()))]));
        let provider = NimProvider::new(Box::new(Shared(http.clone())));
        let graph = provider
            .propose_graph(FAKE_KEY, "Chlorophyll captures light.")
            .unwrap();
        assert_eq!(graph.nodes.len(), 2);
        let (url, body) = http.calls.lock().unwrap()[0].clone();
        assert!(url.ends_with("/v1/chat/completions"));
        assert!(body.contains("guided_json"));
        assert!(body.contains(DEFAULT_TEXT_MODEL));
        assert!(!body.contains(FAKE_KEY));
        assert_eq!(
            NimProvider::production().config().base_url,
            DEFAULT_BASE_URL
        );
    }

    #[test]
    fn repairs_once() {
        let http = ScriptedHttp::new(vec![Ok(envelope("not json")), Ok(envelope(&fixture()))]);
        let provider = NimProvider::new(Box::new(http));
        let graph = provider.propose_graph(FAKE_KEY, "Photosynthesis.").unwrap();
        assert_eq!(graph.nodes.len(), 2);
    }

    #[test]
    fn custom_base_url_is_used_for_the_model_list() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(HttpResponse {
            status: 200,
            body: serde_json::json!({"object": "list", "data": []}).to_string(),
        })]));
        let provider = NimProvider::with_config(
            Box::new(Shared(http.clone())),
            NimConfig {
                base_url: "http://127.0.0.1:8000/v1/".into(),
                text_model: "local/text".into(),
                vision_model: "local/vision".into(),
            },
        );
        provider.set_config(provider.config());
        provider.test_connection(FAKE_KEY).unwrap();
        assert_eq!(
            http.calls.lock().unwrap()[0].0,
            "http://127.0.0.1:8000/v1/models"
        );
    }

    #[test]
    fn vision_uses_one_chat_completion_and_keeps_the_source() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(envelope(&fixture()))]));
        let provider = NimProvider::new(Box::new(Shared(http.clone())));
        let source_id = "22222222-2222-4222-8222-222222222222";
        let graph = provider
            .propose_graph_from_image(FAKE_KEY, source_id, "image/png", b"\x89PNG\r\n\x1a\nrest")
            .unwrap();
        assert!(graph
            .nodes
            .iter()
            .all(|node| node.source_ids == [source_id]));
        let (url, body) = http.calls.lock().unwrap()[0].clone();
        assert!(url.ends_with("/chat/completions"));
        assert!(body.contains(DEFAULT_VISION_MODEL));
        assert!(body.contains("image_url"));
        assert!(!body.contains(FAKE_KEY));
        assert_eq!(http.calls.lock().unwrap().len(), 1);
    }

    struct Shared(std::sync::Arc<ScriptedHttp>);

    impl HttpClient for Shared {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            self.0.execute(request)
        }
    }
}
