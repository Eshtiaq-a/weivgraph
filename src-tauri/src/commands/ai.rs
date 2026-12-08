//! Credential commands. `apiKey` is read once and is not logged, stored in
//! SQLite, or copied into the response or the error string.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::ai::{redact, AiGraphResponse, AiProvider, DEFAULT_GEMINI_MODEL, PROVIDER_ID};
use crate::db::ids::check_uuid;
use crate::error::AppError;
use crate::limits::char_len;
use crate::secrets::SecretStore;
use crate::state::AppState;

use super::{lock_ai, lock_secrets, lock_workspace, reject};

const PROVIDER: &str = PROVIDER_ID;
const KEY_MESSAGE: &str = "apiKey must be a string of 10 to 512 characters";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialsStatus {
    pub configured: bool,
    pub provider: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialFlag {
    pub configured: bool,
}

#[tauri::command]
pub fn ai_credentials_status(state: State<'_, AppState>) -> Result<CredentialsStatus, String> {
    let secrets = lock_secrets(&state);
    credentials_status(secrets.as_ref()).map_err(reject)
}

#[tauri::command]
pub fn ai_set_credential(
    state: State<'_, AppState>,
    request: Value,
) -> Result<CredentialFlag, String> {
    let secrets = lock_secrets(&state);
    set_credential(secrets.as_ref(), request).map_err(reject)
}

#[tauri::command]
pub fn ai_clear_credential(state: State<'_, AppState>) -> Result<CredentialFlag, String> {
    let secrets = lock_secrets(&state);
    clear_credential(secrets.as_ref()).map_err(reject)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub provider: &'static str,
    pub model: &'static str,
}

#[tauri::command]
pub fn ai_test_connection(state: State<'_, AppState>) -> Result<ConnectionTestResult, String> {
    let secrets = lock_secrets(&state);
    let ai = lock_ai(&state);
    test_connection(secrets.as_ref(), ai.as_ref()).map_err(reject)
}

pub(crate) fn test_connection(
    store: &dyn SecretStore,
    ai: &dyn AiProvider,
) -> Result<ConnectionTestResult, AppError> {
    let api_key = store
        .api_key()?
        .ok_or_else(|| AppError::unconfigured("NVIDIA NIM API key is not configured"))?;
    ai.test_connection(&api_key)
        .map_err(|err| AppError::new(err.code, redact(&err.message, &api_key, 500)))?;
    Ok(ConnectionTestResult {
        ok: true,
        provider: PROVIDER_ID,
        model: DEFAULT_GEMINI_MODEL,
    })
}

pub(crate) fn credentials_status(store: &dyn SecretStore) -> Result<CredentialsStatus, AppError> {
    Ok(CredentialsStatus {
        configured: store.is_configured()?,
        provider: PROVIDER,
    })
}

pub(crate) fn set_credential(
    store: &dyn SecretStore,
    request: Value,
) -> Result<CredentialFlag, AppError> {
    let api_key = parse_api_key(request)?;
    store.set_api_key(&api_key)?;
    Ok(CredentialFlag { configured: true })
}

pub(crate) fn clear_credential(store: &dyn SecretStore) -> Result<CredentialFlag, AppError> {
    store.clear_api_key()?;
    Ok(CredentialFlag { configured: false })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeOutcome {
    pub proposal_id: String,
    pub project_id: String,
    pub model: String,
    pub proposal: AiGraphResponse,
    pub warnings: Vec<String>,
}

#[tauri::command]
#[allow(dead_code)]
pub fn ai_analyze(state: State<'_, AppState>, request: Value) -> Result<AnalyzeOutcome, String> {
    if request.get("sourceId").is_some() {
        let loaded = {
            let workspace = lock_workspace(&state);
            load_ready_image(workspace.connection(), &request).map_err(reject)?
        };
        let secrets = lock_secrets(&state);
        let ai = lock_ai(&state);
        return analyze_image(secrets.as_ref(), ai.as_ref(), loaded).map_err(reject);
    }
    let secrets = lock_secrets(&state);
    let ai = lock_ai(&state);
    analyze_text(secrets.as_ref(), ai.as_ref(), request).map_err(reject)
}

/// Plain-text analyze. The model proposal is validated before it is returned.
/// The API key is not part of the result.
pub(crate) fn analyze_text(
    store: &dyn SecretStore,
    ai: &dyn AiProvider,
    request: Value,
) -> Result<AnalyzeOutcome, AppError> {
    let text_request = parse_analyze_text(request)?;
    let api_key = store
        .api_key()?
        .ok_or_else(|| AppError::unconfigured("NVIDIA NIM API key is not configured"))?;
    let proposal = ai
        .propose_graph(&api_key, &text_request.text)
        .map_err(|err| AppError::new(err.code, redact(&err.message, &api_key, 500)))?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: text_request.project_id,
        model: DEFAULT_GEMINI_MODEL.to_string(),
        proposal,
        warnings: Vec::new(),
    })
}

#[derive(Debug)]
struct LoadedImage {
    project_id: String,
    source_id: String,
    mime: &'static str,
    bytes: Vec<u8>,
}

fn load_ready_image(conn: &rusqlite::Connection, request: &Value) -> Result<LoadedImage, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        project_id: String,
        source_id: String,
    }

    let raw: Raw = serde_json::from_value(request.clone())
        .map_err(|_| AppError::validation("projectId and sourceId must be UUIDs"))?;
    crate::db::ids::check_uuid(&raw.project_id, "projectId")?;
    let source = crate::db::repo::sources::get(conn, &raw.source_id)?;
    if source.project_id != raw.project_id {
        return Err(AppError::not_found("source is not in this project"));
    }
    if source.kind != "image" || source.extract_status != "ready" {
        return Err(AppError::validation(
            "image analysis requires a ready image source",
        ));
    }
    let raw_uri = source
        .raw_uri
        .ok_or_else(|| AppError::validation("image source has no file"))?;
    let file = crate::extract::read_classified(&raw_uri)?;
    if !file.import_type.is_image() {
        return Err(AppError::validation("file contents do not match the type"));
    }
    if source.checksum.as_deref() != Some(file.checksum.as_str()) {
        return Err(AppError::validation("image file changed since import"));
    }
    let mime = file
        .import_type
        .mime()
        .ok_or_else(|| AppError::validation("file contents do not match the type"))?;
    Ok(LoadedImage {
        project_id: raw.project_id,
        source_id: source.id,
        mime,
        bytes: file.bytes,
    })
}

/// One vision call. The proposal is returned and not written to SQLite.
fn analyze_image(
    store: &dyn SecretStore,
    ai: &dyn AiProvider,
    image: LoadedImage,
) -> Result<AnalyzeOutcome, AppError> {
    let api_key = store
        .api_key()?
        .ok_or_else(|| AppError::unconfigured("NVIDIA NIM API key is not configured"))?;
    let proposal = ai
        .propose_graph_from_image(&api_key, &image.source_id, image.mime, &image.bytes)
        .map_err(|err| AppError::new(err.code, redact(&err.message, &api_key, 500)))?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: image.project_id,
        model: ai.vision_model(),
        proposal,
        warnings: Vec::new(),
    })
}

fn parse_analyze_text(value: Value) -> Result<AnalyzeTextRequest, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        project_id: String,
        text: String,
    }

    let raw: Raw = serde_json::from_value(value)
        .map_err(|_| AppError::validation("projectId must be a UUID and text must be a string"))?;
    check_uuid(&raw.project_id, "projectId")?;
    let text = raw.text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::validation("Source text is empty"));
    }
    if char_len(&text) > crate::limits::MAX_ANALYZE_CONTEXT_CHARS {
        return Err(AppError::validation(format!(
            "Analyze context exceeds {} characters",
            crate::limits::MAX_ANALYZE_CONTEXT_CHARS
        )));
    }
    Ok(AnalyzeTextRequest {
        project_id: raw.project_id,
        text,
    })
}

struct AnalyzeTextRequest {
    project_id: String,
    text: String,
}

fn parse_api_key(value: Value) -> Result<String, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Request {
        api_key: String,
    }

    let request: Request =
        serde_json::from_value(value).map_err(|_| AppError::validation(KEY_MESSAGE))?;
    let len = char_len(&request.api_key);
    if !(10..=512).contains(&len) {
        return Err(AppError::validation(KEY_MESSAGE));
    }
    Ok(request.api_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AiGraphResponse, DEFAULT_GEMINI_MODEL, DEFAULT_VISION_MODEL};
    use crate::secrets::MemorySecretStore;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    #[test]
    fn status_set_and_clear_never_return_the_key() {
        let store = MemorySecretStore::new();
        let missing = credentials_status(&store).unwrap();
        assert_eq!(
            serde_json::to_string(&missing).unwrap(),
            format!(r#"{{"configured":false,"provider":"{PROVIDER}"}}"#)
        );

        let set = set_credential(&store, serde_json::json!({ "apiKey": FAKE_KEY })).unwrap();
        let set_json = serde_json::to_string(&set).unwrap();
        assert_eq!(set_json, r#"{"configured":true}"#);
        assert!(!set_json.contains(FAKE_KEY));

        let ready = credentials_status(&store).unwrap();
        let ready_json = serde_json::to_string(&ready).unwrap();
        assert_eq!(
            ready_json,
            format!(r#"{{"configured":true,"provider":"{PROVIDER}"}}"#)
        );
        assert!(!ready_json.contains(FAKE_KEY));

        let cleared = clear_credential(&store).unwrap();
        assert_eq!(
            serde_json::to_string(&cleared).unwrap(),
            r#"{"configured":false}"#
        );
        assert!(!store.is_configured().unwrap());
    }

    #[test]
    fn invalid_key_errors_do_not_echo_the_secret() {
        let store = MemorySecretStore::new();
        let short = set_credential(&store, serde_json::json!({ "apiKey": "LEAK" })).unwrap_err();
        assert_eq!(short.message, KEY_MESSAGE);
        assert!(!short.to_invoke_string().contains("LEAK"));

        let extra = set_credential(
            &store,
            serde_json::json!({ "apiKey": FAKE_KEY, "saved": true }),
        )
        .unwrap_err();
        assert_eq!(extra.message, KEY_MESSAGE);
        assert!(!extra.to_invoke_string().contains(FAKE_KEY));
        assert!(!store.is_configured().unwrap());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn linux_store_rejects_without_saving_or_echoing_the_key() {
        let store = crate::secrets::platform_store();
        let err =
            set_credential(store.as_ref(), serde_json::json!({ "apiKey": FAKE_KEY })).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Unsupported);
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
        let status = credentials_status(store.as_ref()).unwrap_err();
        assert_eq!(status.code, crate::error::AppErrorCode::Unsupported);
    }

    struct FakeAi {
        fail_with: Option<String>,
        seen: std::sync::Mutex<Option<String>>,
    }

    impl AiProvider for FakeAi {
        fn test_connection(&self, api_key: &str) -> Result<(), AppError> {
            *self.seen.lock().unwrap() = Some(api_key.to_string());
            match &self.fail_with {
                Some(message) => Err(AppError::network(message.clone())),
                None => Ok(()),
            }
        }

        fn propose_graph(
            &self,
            _api_key: &str,
            _source_text: &str,
        ) -> Result<AiGraphResponse, AppError> {
            Err(AppError::unsupported(
                "connection test does not build a graph",
            ))
        }
    }

    #[test]
    fn connection_test_reports_the_pinned_model_and_hides_the_key() {
        let store = MemorySecretStore::new();
        let ai = FakeAi {
            fail_with: None,
            seen: std::sync::Mutex::new(None),
        };
        let missing = test_connection(&store, &ai).unwrap_err();
        assert_eq!(missing.code, crate::error::AppErrorCode::Unconfigured);
        assert!(ai.seen.lock().unwrap().is_none());

        store.set_api_key(FAKE_KEY).unwrap();
        let ok = test_connection(&store, &ai).unwrap();
        let json = serde_json::to_string(&ok).unwrap();
        assert_eq!(
            json,
            format!(r#"{{"ok":true,"provider":"{PROVIDER}","model":"{DEFAULT_GEMINI_MODEL}"}}"#)
        );
        assert!(!json.contains(FAKE_KEY));
        assert_eq!(ai.seen.lock().unwrap().as_deref(), Some(FAKE_KEY));
    }

    #[test]
    fn connection_test_redacts_the_key_from_a_provider_error() {
        let store = MemorySecretStore::new();
        store.set_api_key(FAKE_KEY).unwrap();
        let ai = FakeAi {
            fail_with: Some(format!("timeout talking to {FAKE_KEY}")),
            seen: std::sync::Mutex::new(None),
        };
        let err = test_connection(&store, &ai).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Network);
        assert!(err.message.contains("[redacted]"));
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
    }

    use std::collections::VecDeque;
    use std::sync::Mutex;

    use crate::ai::{HttpClient, HttpRequest, HttpResponse};

    struct ScriptedHttp {
        responses: Mutex<VecDeque<Result<HttpResponse, AppError>>>,
        calls: Mutex<Vec<String>>,
    }

    impl ScriptedHttp {
        fn new(responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl HttpClient for ScriptedHttp {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            assert!(
                !request.url.contains(&request.api_key),
                "API key must stay out of the URL"
            );
            let body = request
                .body
                .as_ref()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                .unwrap_or_default();
            assert!(
                !body.contains(&request.api_key),
                "API key must stay out of the prompt body"
            );
            self.calls.lock().unwrap().push(request.url.clone());
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| {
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
            body: serde_json::json!({
                "choices": [{
                    "message": { "role": "assistant", "content": text },
                    "finish_reason": "stop"
                }]
            })
            .to_string(),
        }
    }

    fn text_request(text: &str) -> serde_json::Value {
        serde_json::json!({
            "projectId": "11111111-1111-4111-8111-111111111111",
            "text": text
        })
    }

    #[test]
    fn analyze_returns_a_graph_from_fake_http_without_the_key() {
        let store = MemorySecretStore::new();
        store.set_api_key(FAKE_KEY).unwrap();
        let http = ScriptedHttp::new(vec![Ok(envelope(&fixture()))]);
        let ai = crate::ai::GeminiProvider::new(Box::new(http));
        let result =
            analyze_text(&store, &ai, text_request("Chlorophyll captures light.")).unwrap();
        assert_eq!(result.model, DEFAULT_GEMINI_MODEL);
        assert_eq!(result.proposal.nodes.len(), 2);
        assert_eq!(result.project_id, "11111111-1111-4111-8111-111111111111");
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains(FAKE_KEY));
        assert!(!json.contains("position"));
        assert!(json.contains("tmp_photosynthesis"));
    }

    #[test]
    fn analyze_repairs_once_then_returns_the_graph() {
        let store = MemorySecretStore::new();
        store.set_api_key(FAKE_KEY).unwrap();
        let invalid = envelope("```json\n{\"nodes\":[],\"position\":1}\n```");
        let http = ScriptedHttp::new(vec![Ok(invalid), Ok(envelope(&fixture()))]);
        let ai = crate::ai::GeminiProvider::new(Box::new(http));
        let result = analyze_text(&store, &ai, text_request("Photosynthesis.")).unwrap();
        assert_eq!(result.proposal.edges[0].relation, "parent_of");
        assert!(!serde_json::to_string(&result).unwrap().contains(FAKE_KEY));
    }

    #[test]
    fn analyze_reports_a_useful_error_when_repair_fails() {
        let store = MemorySecretStore::new();
        store.set_api_key(FAKE_KEY).unwrap();
        let http = ScriptedHttp::new(vec![Ok(envelope("not json")), Ok(envelope("not json"))]);
        let ai = crate::ai::GeminiProvider::new(Box::new(http));
        let err = analyze_text(&store, &ai, text_request("Photosynthesis.")).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        assert!(err.message.contains("one repair attempt"));
        assert!(!err.to_invoke_string().contains(FAKE_KEY));
    }

    #[test]
    fn analyze_does_not_call_gemini_without_a_key_or_text() {
        let store = MemorySecretStore::new();
        let http = ScriptedHttp::new(vec![]);
        let ai = crate::ai::GeminiProvider::new(Box::new(http));
        let missing = analyze_text(&store, &ai, text_request("Photosynthesis.")).unwrap_err();
        assert_eq!(missing.code, crate::error::AppErrorCode::Unconfigured);
        store.set_api_key(FAKE_KEY).unwrap();
        let empty = analyze_text(&store, &ai, text_request("   ")).unwrap_err();
        assert_eq!(empty.code, crate::error::AppErrorCode::Validation);
        assert!(empty.message.contains("empty"));
    }

    #[test]
    fn image_analyze_returns_the_proposal_without_storing_it() {
        let mut workspace = crate::db::Workspace::open_in_memory().unwrap();
        let project = crate::db::repo::projects::create(workspace.connection(), "Atlas").unwrap();
        let dir = std::env::temp_dir().join(format!("weivgraph-vis-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shot.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\nrest").unwrap();
        let imported = crate::db::repo::sources::import_paths(
            workspace.connection_mut(),
            &project.id,
            &[path.to_string_lossy().into_owned()],
        )
        .unwrap();
        assert!(imported[0].extract.is_none());
        let request = serde_json::json!({
            "projectId": project.id,
            "sourceId": imported[0].source.id,
        });
        let loaded = load_ready_image(workspace.connection(), &request).unwrap();
        let store = MemorySecretStore::new();
        store.set_api_key(FAKE_KEY).unwrap();
        let http = ScriptedHttp::new(vec![Ok(envelope(&fixture()))]);
        let ai = crate::ai::GeminiProvider::new(Box::new(http));
        let result = analyze_image(&store, &ai, loaded).unwrap();
        assert_eq!(result.model, DEFAULT_VISION_MODEL);
        let source_id = imported[0].source.id.clone();
        assert!(result
            .proposal
            .nodes
            .iter()
            .all(|node| node.source_ids == [source_id.clone()]));
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains(FAKE_KEY));
        let runs: i64 = workspace
            .connection()
            .query_row("SELECT COUNT(*) FROM generation_runs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(runs, 0);

        let note = crate::db::repo::sources::create_note(
            workspace.connection_mut(),
            &project.id,
            "Field",
            "Water moves downhill.",
        )
        .unwrap();
        let note_request = serde_json::json!({
            "projectId": project.id,
            "sourceId": note.source.id,
        });
        let err = load_ready_image(workspace.connection(), &note_request).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
