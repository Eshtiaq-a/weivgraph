//! Google Gemini backup provider. The API key travels in `x-goog-api-key`.

use std::sync::Mutex;

use base64::Engine;
use serde_json::{json, Value};

#[cfg(test)]
use super::http::HttpResponse;
use super::http::{redact, HttpClient, HttpRequest, UreqClient};
use super::parse::AiGraphResponse;
use super::repair::{
    propose_prompt_with_one_repair, propose_with_one_repair, status_error, ModelStep,
};
use crate::error::AppError;

/// Pinned with `DEFAULT_GEMINI_MODEL` in `src/contracts/ai.ts`.
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
/// Gemini 2.5 Flash accepts one image in a single `generateContent` call.
pub const DEFAULT_GEMINI_VISION_MODEL: &str = "gemini-2.5-flash";
#[allow(dead_code)]
pub const PROVIDER_ID: &str = "gemini";

const API_ROOT: &str = "https://generativelanguage.googleapis.com/v1beta/models";

pub trait AiProvider: Send + Sync {
    #[allow(dead_code)]
    fn id(&self) -> &'static str {
        PROVIDER_ID
    }
    fn text_model(&self) -> String {
        DEFAULT_GEMINI_MODEL.to_string()
    }
    #[allow(dead_code)]
    fn vision_model(&self) -> String {
        DEFAULT_GEMINI_VISION_MODEL.to_string()
    }
    fn test_connection(&self, api_key: &str) -> Result<(), AppError>;
    fn propose_graph(&self, api_key: &str, source_text: &str) -> Result<AiGraphResponse, AppError>;
    fn propose_graph_with_prompt(
        &self,
        api_key: &str,
        prompt: &str,
    ) -> Result<AiGraphResponse, AppError> {
        self.propose_graph(api_key, prompt)
    }
    fn propose_graph_from_image(
        &self,
        api_key: &str,
        source_id: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<AiGraphResponse, AppError>;
    fn complete_text(&self, _api_key: &str, _prompt: &str) -> Result<String, AppError> {
        Err(AppError::unsupported(
            "text completion is not implemented for this provider",
        ))
    }
}

pub struct GeminiProvider {
    http: Box<dyn HttpClient>,
    text_model: Mutex<String>,
    vision_model: Mutex<String>,
}

impl GeminiProvider {
    pub fn new(http: Box<dyn HttpClient>) -> Self {
        Self {
            http,
            text_model: Mutex::new(DEFAULT_GEMINI_MODEL.to_string()),
            vision_model: Mutex::new(DEFAULT_GEMINI_VISION_MODEL.to_string()),
        }
    }

    pub fn set_models(&self, text_model: String, vision_model: String) {
        *self.text_model.lock().unwrap_or_else(|p| p.into_inner()) = text_model;
        *self.vision_model.lock().unwrap_or_else(|p| p.into_inner()) = vision_model;
    }

    fn text(&self) -> String {
        self.text_model
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

pub fn production_gemini() -> GeminiProvider {
    GeminiProvider::new(Box::new(UreqClient::new()))
}

impl AiProvider for GeminiProvider {
    fn id(&self) -> &'static str {
        PROVIDER_ID
    }

    fn text_model(&self) -> String {
        self.text()
    }

    fn vision_model(&self) -> String {
        self.vision_model
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    fn test_connection(&self, api_key: &str) -> Result<(), AppError> {
        let model = self.text();
        let response = self.http.execute_google(&HttpRequest {
            method: "GET",
            url: format!("{API_ROOT}/{model}"),
            api_key: api_key.to_string(),
            body: None,
        })?;
        if let Some(err) = status_error("Gemini", response.status) {
            return Err(err);
        }
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|_| AppError::provider("Gemini model lookup was not JSON"))?;
        let expected = format!("models/{model}");
        if value.get("name").and_then(Value::as_str) != Some(expected.as_str()) {
            return Err(AppError::provider(format!(
                "Gemini model {model} was not available"
            )));
        }
        Ok(())
    }

    fn propose_graph(&self, api_key: &str, source_text: &str) -> Result<AiGraphResponse, AppError> {
        propose_with_one_repair(api_key, source_text, "Gemini", |prompt| {
            self.complete(api_key, prompt)
        })
    }

    fn propose_graph_with_prompt(
        &self,
        api_key: &str,
        prompt: &str,
    ) -> Result<AiGraphResponse, AppError> {
        propose_prompt_with_one_repair(api_key, prompt, "Gemini", |step_prompt| {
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
            "Gemini",
            mime,
            bytes,
            |prompt| self.complete_vision(api_key, prompt, mime, bytes),
            |prompt| self.complete(api_key, prompt),
        )
    }

    fn complete_text(&self, api_key: &str, prompt: &str) -> Result<String, AppError> {
        if api_key.trim().is_empty() {
            return Err(AppError::unconfigured("Gemini API key is not configured"));
        }
        if prompt.trim().is_empty() {
            return Err(AppError::validation("Prompt is empty"));
        }
        let safe_prompt = redact(prompt, api_key, usize::MAX);
        let model = self.text();
        let body = json!({
            "contents": [{ "role": "user", "parts": [{ "text": safe_prompt }] }],
            "generationConfig": {
                "temperature": 0.3
            }
        });
        let response = self
            .http
            .execute_google(&HttpRequest {
                method: "POST",
                url: format!("{API_ROOT}/{model}:generateContent"),
                api_key: api_key.to_string(),
                body: Some(body.to_string().into_bytes()),
            })
            .map_err(|err| AppError::new(err.code, redact(&err.message, api_key, 500)))?;
        if let Some(err) = status_error("Gemini", response.status) {
            return Err(err);
        }
        match classify_gemini(&response.body)? {
            ModelStep::Text(text) => Ok(text.trim().to_string()),
            ModelStep::Repairable { reason, .. } => Err(AppError::provider(redact(
                &format!("Gemini returned empty text: {reason}"),
                api_key,
                500,
            ))),
        }
    }
}

impl GeminiProvider {
    fn complete(&self, api_key: &str, prompt: &str) -> Result<ModelStep, AppError> {
        let model = self.text();
        let body = json!({
            "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
            "generationConfig": {
                "temperature": 0.2,
                "responseMimeType": "application/json"
            }
        });
        let response = self.http.execute_google(&HttpRequest {
            method: "POST",
            url: format!("{API_ROOT}/{model}:generateContent"),
            api_key: api_key.to_string(),
            body: Some(body.to_string().into_bytes()),
        })?;
        if let Some(err) = status_error("Gemini", response.status) {
            return Err(err);
        }
        classify_gemini(&response.body)
    }

    fn complete_vision(
        &self,
        api_key: &str,
        prompt: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<ModelStep, AppError> {
        let model = self.vision_model();
        let body = json!({
            "contents": [{
                "role": "user",
                "parts": [
                    { "text": prompt },
                    {
                        "inlineData": {
                            "mimeType": mime,
                            "data": base64::engine::general_purpose::STANDARD.encode(bytes)
                        }
                    }
                ]
            }],
            "generationConfig": {
                "temperature": 0.2,
                "responseMimeType": "application/json"
            }
        });
        let response = self.http.execute_google(&HttpRequest {
            method: "POST",
            url: format!("{API_ROOT}/{model}:generateContent"),
            api_key: api_key.to_string(),
            body: Some(body.to_string().into_bytes()),
        })?;
        if let Some(err) = status_error("Gemini", response.status) {
            return Err(err);
        }
        classify_gemini(&response.body)
    }
}

fn classify_gemini(body: &str) -> Result<ModelStep, AppError> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Ok(ModelStep::Repairable {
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
        return Ok(ModelStep::Repairable {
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
        return Ok(ModelStep::Repairable {
            rejected: body.to_string(),
            reason: "Gemini returned no candidate text".to_string(),
        });
    }
    Ok(ModelStep::Text(text))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    struct ScriptedHttp {
        responses: Mutex<Vec<Result<HttpResponse, AppError>>>,
        calls: Mutex<Vec<String>>,
        bodies: Mutex<Vec<String>>,
    }

    impl ScriptedHttp {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: Mutex::new(responses),
                calls: Mutex::new(Vec::new()),
                bodies: Mutex::new(Vec::new()),
            }
        }
    }

    impl HttpClient for ScriptedHttp {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            assert!(!request.url.contains(&request.api_key));
            let body = request
                .body
                .as_ref()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default();
            assert!(!body.contains(&request.api_key));
            self.calls.lock().unwrap().push(request.url.clone());
            self.bodies.lock().unwrap().push(body);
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
                "candidates": [{ "content": { "parts": [{ "text": text }] } }]
            })
            .to_string(),
        }
    }

    #[test]
    fn propose_graph_reads_a_gemini_candidate() {
        let http = ScriptedHttp::new(vec![Ok(envelope(&fixture()))]);
        let provider = GeminiProvider::new(Box::new(http));
        let graph = provider
            .propose_graph(FAKE_KEY, "Chlorophyll captures light.")
            .unwrap();
        assert_eq!(graph.nodes.len(), 2);
        provider.set_models(
            DEFAULT_GEMINI_MODEL.to_string(),
            DEFAULT_GEMINI_VISION_MODEL.to_string(),
        );
        assert_eq!(provider.id(), "gemini");
        assert_eq!(provider.text_model(), DEFAULT_GEMINI_MODEL);
        assert_eq!(provider.vision_model(), DEFAULT_GEMINI_VISION_MODEL);
    }

    #[test]
    fn one_repair_then_a_valid_graph() {
        let http = ScriptedHttp::new(vec![
            Ok(envelope("```json\n{\"nodes\":[],\"position\":1}\n```")),
            Ok(envelope(&fixture())),
        ]);
        let provider = GeminiProvider::new(Box::new(http));
        let graph = provider.propose_graph(FAKE_KEY, "Photosynthesis.").unwrap();
        assert_eq!(graph.edges[0].relation, "parent_of");
    }

    #[test]
    fn connection_uses_the_model_resource() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(HttpResponse {
            status: 200,
            body: serde_json::json!({ "name": "models/gemini-2.5-flash" }).to_string(),
        })]));
        let provider = GeminiProvider::new(Box::new(Shared(http.clone())));
        provider.test_connection(FAKE_KEY).unwrap();
        let seen = http.calls.lock().unwrap().clone();
        assert_eq!(
            seen,
            vec![
                "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash"
                    .to_string()
            ]
        );
    }

    #[test]
    fn vision_sends_one_multimodal_generate_content_call() {
        let http = std::sync::Arc::new(ScriptedHttp::new(vec![Ok(envelope(&fixture()))]));
        let provider = GeminiProvider::new(Box::new(Shared(http.clone())));
        let source_id = "22222222-2222-4222-8222-222222222222";
        let graph = provider
            .propose_graph_from_image(FAKE_KEY, source_id, "image/png", b"\x89PNG\r\n\x1a\nrest")
            .unwrap();
        assert!(graph
            .nodes
            .iter()
            .all(|node| node.source_ids == [source_id]));
        assert_eq!(http.calls.lock().unwrap().len(), 1);
        assert!(http.calls.lock().unwrap()[0].contains(":generateContent"));
        assert!(http.bodies.lock().unwrap()[0].contains("inlineData"));
        assert!(!http.bodies.lock().unwrap()[0].contains(FAKE_KEY));
    }

    struct Shared(std::sync::Arc<ScriptedHttp>);

    impl HttpClient for Shared {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            self.0.execute(request)
        }
    }
}
