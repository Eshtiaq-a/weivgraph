//! Credential and analyze commands. API keys cross IPC once and are not logged,
//! stored in SQLite, or copied into a response or an error string.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::ai::{
    analyze_image_with_fallback, analyze_with_fallback, redact, AiGraphResponse, AiProvider,
    AiSettings, ProviderKind,
};
use crate::db::ids::check_uuid;
use crate::error::AppError;
use crate::limits::char_len;
use crate::secrets::{CredentialSlot, SecretStore};
use crate::state::AppState;

use super::{lock_ai_settings, lock_gemini, lock_nim, lock_secrets, reject};

const KEY_MESSAGE: &str = "apiKey must be a string of 10 to 512 characters";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub configured: bool,
    pub key_suffix: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialsStatus {
    pub primary: String,
    pub fallback: bool,
    pub nim: KeyStatus,
    pub gemini: KeyStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialFlag {
    pub configured: bool,
    pub provider: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeOutcome {
    pub proposal_id: String,
    pub project_id: String,
    pub provider: String,
    pub model: String,
    pub proposal: AiGraphResponse,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsResponse {
    pub primary: String,
    pub fallback: bool,
    pub nim_base_url: String,
    pub nim_text_model: String,
    pub nim_vision_model: String,
    pub gemini_text_model: String,
    pub gemini_vision_model: String,
}

#[tauri::command]
pub fn ai_credentials_status(state: State<'_, AppState>) -> Result<CredentialsStatus, String> {
    let secrets = lock_secrets(&state);
    let settings = lock_ai_settings(&state);
    credentials_status(secrets.as_ref(), &settings).map_err(reject)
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
pub fn ai_clear_credential(
    state: State<'_, AppState>,
    request: Value,
) -> Result<CredentialFlag, String> {
    let secrets = lock_secrets(&state);
    clear_credential(secrets.as_ref(), request).map_err(reject)
}

#[tauri::command]
pub fn ai_test_connection(state: State<'_, AppState>) -> Result<ConnectionTestResult, String> {
    let settings = lock_ai_settings(&state);
    test_provider(&state, settings.primary)
}

#[tauri::command]
pub fn ai_test_nim_connection(state: State<'_, AppState>) -> Result<ConnectionTestResult, String> {
    test_provider(&state, ProviderKind::Nim)
}

#[tauri::command]
pub fn ai_test_gemini_connection(
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    test_provider(&state, ProviderKind::Gemini)
}

#[tauri::command]
pub fn ai_get_settings(state: State<'_, AppState>) -> Result<AiSettingsResponse, String> {
    Ok(settings_response(&lock_ai_settings(&state)))
}

#[tauri::command]
pub fn ai_set_settings(
    state: State<'_, AppState>,
    request: Value,
) -> Result<AiSettingsResponse, String> {
    let mut settings = lock_ai_settings(&state);
    apply_settings(&mut settings, request).map_err(reject)?;
    let nim = lock_nim(&state);
    let gemini = lock_gemini(&state);
    nim.set_config(crate::ai::NimConfig {
        base_url: settings.nim_base_url.clone(),
        text_model: settings.nim_text_model.clone(),
        vision_model: settings.nim_vision_model.clone(),
    });
    gemini.set_models(
        settings.gemini_text_model.clone(),
        settings.gemini_vision_model.clone(),
    );
    Ok(settings_response(&settings))
}

#[tauri::command]
#[allow(dead_code)]
pub fn ai_analyze(state: State<'_, AppState>, request: Value) -> Result<AnalyzeOutcome, String> {
    if request.get("sourceId").is_some() {
        let loaded = {
            let workspace = super::lock_workspace(&state);
            load_ready_image(workspace.connection(), &request).map_err(reject)?
        };
        let secrets = lock_secrets(&state);
        let settings = lock_ai_settings(&state);
        let nim = lock_nim(&state);
        let gemini = lock_gemini(&state);
        return analyze_image(secrets.as_ref(), &settings, &nim, &gemini, loaded).map_err(reject);
    }
    let secrets = lock_secrets(&state);
    let settings = lock_ai_settings(&state);
    let nim = lock_nim(&state);
    let gemini = lock_gemini(&state);
    analyze_text(secrets.as_ref(), &settings, &nim, &gemini, request).map_err(reject)
}

fn test_provider(state: &AppState, kind: ProviderKind) -> Result<ConnectionTestResult, String> {
    let secrets = lock_secrets(state);
    let slot = slot_for(kind);
    let api_key = secrets.api_key(slot).map_err(reject)?.ok_or_else(|| {
        reject(AppError::unconfigured(format!(
            "{} API key is not configured",
            kind.as_str()
        )))
    })?;
    let result = match kind {
        ProviderKind::Nim => lock_nim(state).test_connection(&api_key),
        ProviderKind::Gemini => lock_gemini(state).test_connection(&api_key),
    };
    result.map_err(|err| reject(AppError::new(err.code, redact(&err.message, &api_key, 500))))?;
    let model = match kind {
        ProviderKind::Nim => lock_nim(state).text_model(),
        ProviderKind::Gemini => lock_gemini(state).text_model(),
    };
    Ok(ConnectionTestResult {
        ok: true,
        provider: kind.as_str().to_string(),
        model,
    })
}

pub(crate) fn credentials_status(
    store: &dyn SecretStore,
    settings: &AiSettings,
) -> Result<CredentialsStatus, AppError> {
    Ok(CredentialsStatus {
        primary: settings.primary.as_str().to_string(),
        fallback: settings.fallback,
        nim: key_status(store, CredentialSlot::Nim)?,
        gemini: key_status(store, CredentialSlot::Gemini)?,
    })
}

fn key_status(store: &dyn SecretStore, slot: CredentialSlot) -> Result<KeyStatus, AppError> {
    let key = store.api_key(slot)?;
    Ok(KeyStatus {
        configured: key.is_some(),
        key_suffix: key.as_deref().map(key_suffix),
    })
}

fn key_suffix(api_key: &str) -> String {
    let count = api_key.chars().count();
    let skip = count.saturating_sub(4);
    api_key.chars().skip(skip).collect()
}

pub(crate) fn set_credential(
    store: &dyn SecretStore,
    request: Value,
) -> Result<CredentialFlag, AppError> {
    let (slot, api_key) = parse_set(request)?;
    store.set_api_key(slot, &api_key)?;
    Ok(CredentialFlag {
        configured: true,
        provider: slot_kind(slot).as_str().to_string(),
    })
}

pub(crate) fn clear_credential(
    store: &dyn SecretStore,
    request: Value,
) -> Result<CredentialFlag, AppError> {
    let slot = parse_provider_only(request)?;
    store.clear_api_key(slot)?;
    Ok(CredentialFlag {
        configured: false,
        provider: slot_kind(slot).as_str().to_string(),
    })
}

pub(crate) fn analyze_text(
    store: &dyn SecretStore,
    settings: &AiSettings,
    nim: &crate::ai::NimProvider,
    gemini: &crate::ai::GeminiProvider,
    request: Value,
) -> Result<AnalyzeOutcome, AppError> {
    let text_request = parse_analyze_text(request)?;
    let nim_key = store.api_key(CredentialSlot::Nim)?;
    let gemini_key = store.api_key(CredentialSlot::Gemini)?;
    let choice = analyze_with_fallback(
        settings,
        nim,
        gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        &text_request.text,
    )?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: text_request.project_id,
        provider: choice.provider.as_str().to_string(),
        model: choice.model,
        proposal: choice.proposal,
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
    check_uuid(&raw.project_id, "projectId")?;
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

/// One vision call on the primary provider, with the existing fallback.
/// The proposal is returned and is not written to SQLite.
fn analyze_image(
    store: &dyn SecretStore,
    settings: &AiSettings,
    nim: &crate::ai::NimProvider,
    gemini: &crate::ai::GeminiProvider,
    image: LoadedImage,
) -> Result<AnalyzeOutcome, AppError> {
    let nim_key = store.api_key(CredentialSlot::Nim)?;
    let gemini_key = store.api_key(CredentialSlot::Gemini)?;
    let choice = analyze_image_with_fallback(
        settings,
        nim,
        gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        &image.source_id,
        image.mime,
        &image.bytes,
    )?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: image.project_id,
        provider: choice.provider.as_str().to_string(),
        model: choice.model,
        proposal: choice.proposal,
        warnings: Vec::new(),
    })
}

fn apply_settings(settings: &mut AiSettings, request: Value) -> Result<(), AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Patch {
        primary: Option<String>,
        fallback: Option<bool>,
        nim_base_url: Option<String>,
        nim_text_model: Option<String>,
        nim_vision_model: Option<String>,
        gemini_text_model: Option<String>,
        gemini_vision_model: Option<String>,
    }
    let patch: Patch = serde_json::from_value(request)
        .map_err(|_| AppError::validation("settings patch is invalid"))?;
    if patch.primary.is_none()
        && patch.fallback.is_none()
        && patch.nim_base_url.is_none()
        && patch.nim_text_model.is_none()
        && patch.nim_vision_model.is_none()
        && patch.gemini_text_model.is_none()
        && patch.gemini_vision_model.is_none()
    {
        return Err(AppError::validation("settings patch is empty"));
    }
    if let Some(primary) = patch.primary {
        settings.primary = ProviderKind::parse(&primary)?;
    }
    if let Some(fallback) = patch.fallback {
        settings.fallback = fallback;
    }
    if let Some(url) = patch.nim_base_url {
        settings.nim_base_url = check_base_url(&url)?;
    }
    if let Some(model) = patch.nim_text_model {
        settings.nim_text_model = check_model(&model)?;
    }
    if let Some(model) = patch.nim_vision_model {
        settings.nim_vision_model = check_model(&model)?;
    }
    if let Some(model) = patch.gemini_text_model {
        settings.gemini_text_model = check_model(&model)?;
    }
    if let Some(model) = patch.gemini_vision_model {
        settings.gemini_vision_model = check_model(&model)?;
    }
    Ok(())
}

fn check_base_url(url: &str) -> Result<String, AppError> {
    let url = url.trim().trim_end_matches('/').to_string();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains('@') {
        return Err(AppError::validation(
            "nimBaseUrl must be an http(s) URL without embedded credentials",
        ));
    }
    Ok(url)
}

fn check_model(model: &str) -> Result<String, AppError> {
    let model = model.trim().to_string();
    if model.is_empty() || model.chars().count() > 200 || model.chars().any(char::is_whitespace) {
        return Err(AppError::validation(
            "model id must be 1 to 200 characters without spaces",
        ));
    }
    Ok(model)
}

fn settings_response(settings: &AiSettings) -> AiSettingsResponse {
    AiSettingsResponse {
        primary: settings.primary.as_str().to_string(),
        fallback: settings.fallback,
        nim_base_url: settings.nim_base_url.clone(),
        nim_text_model: settings.nim_text_model.clone(),
        nim_vision_model: settings.nim_vision_model.clone(),
        gemini_text_model: settings.gemini_text_model.clone(),
        gemini_vision_model: settings.gemini_vision_model.clone(),
    }
}

fn parse_set(value: Value) -> Result<(CredentialSlot, String), AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Request {
        provider: String,
        api_key: String,
    }
    let request: Request =
        serde_json::from_value(value).map_err(|_| AppError::validation(KEY_MESSAGE))?;
    let slot = slot_for(ProviderKind::parse(&request.provider)?);
    let len = char_len(&request.api_key);
    if !(10..=512).contains(&len) {
        return Err(AppError::validation(KEY_MESSAGE));
    }
    Ok((slot, request.api_key))
}

fn parse_provider_only(value: Value) -> Result<CredentialSlot, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Request {
        provider: String,
    }
    let request: Request = serde_json::from_value(value)
        .map_err(|_| AppError::validation("provider must be nim or gemini"))?;
    Ok(slot_for(ProviderKind::parse(&request.provider)?))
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

fn slot_for(kind: ProviderKind) -> CredentialSlot {
    match kind {
        ProviderKind::Nim => CredentialSlot::Nim,
        ProviderKind::Gemini => CredentialSlot::Gemini,
    }
}

fn slot_kind(slot: CredentialSlot) -> ProviderKind {
    match slot {
        CredentialSlot::Nim => ProviderKind::Nim,
        CredentialSlot::Gemini => ProviderKind::Gemini,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{GeminiProvider, HttpClient, HttpRequest, HttpResponse, NimProvider};
    use crate::secrets::MemorySecretStore;

    const NIM_KEY: &str = "nvapi-test-key-not-real";
    const GEMINI_KEY: &str = "test-gemini-key-not-real";

    struct Scripted {
        responses: std::sync::Mutex<Vec<Result<HttpResponse, AppError>>>,
    }

    impl Scripted {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: std::sync::Mutex::new(responses),
            }
        }
    }

    impl HttpClient for Scripted {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            assert!(!request.url.contains(&request.api_key));
            self.responses.lock().unwrap().pop().unwrap_or_else(|| {
                Err(AppError::network(
                    "fake HTTP client has no scripted response",
                ))
            })
        }
    }

    fn graph_response(kind: &str) -> HttpResponse {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .unwrap();
        let body = if kind == "nim" {
            serde_json::json!({ "choices": [{ "message": { "content": text } }] })
        } else {
            serde_json::json!({
                "candidates": [{ "content": { "parts": [{ "text": text }] } }]
            })
        };
        HttpResponse {
            status: 200,
            body: body.to_string(),
        }
    }

    #[test]
    fn status_masks_each_key_to_four_characters() {
        let store = MemorySecretStore::new();
        let settings = AiSettings::default();
        let missing = credentials_status(&store, &settings).unwrap();
        let json = serde_json::to_string(&missing).unwrap();
        assert!(json.contains("\"primary\":\"nim\""));
        assert!(json.contains("\"keySuffix\":null"));
        assert!(!json.contains("nvapi"));

        set_credential(
            &store,
            serde_json::json!({ "provider": "nim", "apiKey": NIM_KEY }),
        )
        .unwrap();
        set_credential(
            &store,
            serde_json::json!({ "provider": "gemini", "apiKey": GEMINI_KEY }),
        )
        .unwrap();
        let ready = serde_json::to_string(&credentials_status(&store, &settings).unwrap()).unwrap();
        assert!(ready.contains("\"keySuffix\":\"real\""));
        assert!(!ready.contains("nvapi-"));
        assert!(!ready.contains("test-gemini-key"));
        clear_credential(&store, serde_json::json!({ "provider": "nim" })).unwrap();
        assert!(store.api_key(CredentialSlot::Nim).unwrap().is_none());
        assert!(store.api_key(CredentialSlot::Gemini).unwrap().is_some());
    }

    #[test]
    fn analyze_names_gemini_when_nim_returns_503() {
        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();
        store
            .set_api_key(CredentialSlot::Gemini, GEMINI_KEY)
            .unwrap();
        let settings = AiSettings::default();
        let nim = NimProvider::new(Box::new(Scripted::new(vec![Ok(HttpResponse {
            status: 503,
            body: "down".into(),
        })])));
        let gemini =
            GeminiProvider::new(Box::new(Scripted::new(vec![Ok(graph_response("gemini"))])));
        let result = analyze_text(
            &store,
            &settings,
            &nim,
            &gemini,
            serde_json::json!({
                "projectId": "11111111-1111-4111-8111-111111111111",
                "text": "Photosynthesis."
            }),
        )
        .unwrap();
        assert_eq!(result.provider, "gemini");
        assert_eq!(result.model, "gemini-2.5-flash");
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains(NIM_KEY));
        assert!(!json.contains(GEMINI_KEY));
    }

    #[test]
    fn settings_default_to_nim_and_can_switch_primary() {
        let mut settings = AiSettings::default();
        assert_eq!(settings.primary, ProviderKind::Nim);
        assert!(settings.fallback);
        apply_settings(
            &mut settings,
            serde_json::json!({ "primary": "gemini", "fallback": false }),
        )
        .unwrap();
        assert_eq!(settings.primary, ProviderKind::Gemini);
        assert!(!settings.fallback);
        let response = settings_response(&settings);
        assert_eq!(
            response.nim_vision_model,
            "nvidia/nemotron-3.5-super-vl-120b-a12b"
        );
        assert_eq!(response.gemini_vision_model, "gemini-2.5-flash");
    }

    #[test]
    fn image_analyze_returns_a_proposal_and_does_not_store_it() {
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
        let request = serde_json::json!({
            "projectId": project.id,
            "sourceId": imported[0].source.id,
        });
        let loaded = load_ready_image(workspace.connection(), &request).unwrap();
        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();
        let settings = AiSettings {
            fallback: false,
            ..AiSettings::default()
        };
        let nim = NimProvider::new(Box::new(Scripted::new(vec![Ok(graph_response("nim"))])));
        let gemini = GeminiProvider::new(Box::new(Scripted::new(vec![])));
        let result = analyze_image(&store, &settings, &nim, &gemini, loaded).unwrap();
        assert_eq!(result.provider, "nim");
        assert_eq!(result.model, "nvidia/nemotron-3.5-super-vl-120b-a12b");
        let source_id = imported[0].source.id.clone();
        assert!(result
            .proposal
            .nodes
            .iter()
            .all(|node| node.source_ids == [source_id.as_str()]));
        assert!(!serde_json::to_string(&result).unwrap().contains(NIM_KEY));
        let runs: i64 = workspace
            .connection()
            .query_row("SELECT COUNT(*) FROM generation_runs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(runs, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
