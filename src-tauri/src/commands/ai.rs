//! Credential commands. `apiKey` is read once and is not logged, stored in
//! SQLite, or copied into the response or the error string.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::ai::{redact, AiProvider, DEFAULT_GEMINI_MODEL, PROVIDER_ID};
use crate::error::AppError;
use crate::limits::char_len;
use crate::secrets::SecretStore;
use crate::state::AppState;

use super::{lock_ai, lock_secrets, reject};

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
        .ok_or_else(|| AppError::unconfigured("Gemini API key is not configured"))?;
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
    use crate::ai::AiGraphResponse;
    use crate::secrets::MemorySecretStore;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    #[test]
    fn status_set_and_clear_never_return_the_key() {
        let store = MemorySecretStore::new();
        let missing = credentials_status(&store).unwrap();
        assert_eq!(
            serde_json::to_string(&missing).unwrap(),
            r#"{"configured":false,"provider":"gemini"}"#
        );

        let set = set_credential(&store, serde_json::json!({ "apiKey": FAKE_KEY })).unwrap();
        let set_json = serde_json::to_string(&set).unwrap();
        assert_eq!(set_json, r#"{"configured":true}"#);
        assert!(!set_json.contains(FAKE_KEY));

        let ready = credentials_status(&store).unwrap();
        let ready_json = serde_json::to_string(&ready).unwrap();
        assert_eq!(ready_json, r#"{"configured":true,"provider":"gemini"}"#);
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
            r#"{"ok":true,"provider":"gemini","model":"gemini-2.5-flash"}"#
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
}
