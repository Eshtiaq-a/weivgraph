//! Gemini API key storage.
//!
//! macOS writes the login Keychain. Other platforms return `unsupported`.
//! There is no file, Secret Service, or environment-variable store.
//! The key must not be logged, returned to the webview, or written to SQLite.

#[cfg(test)]
mod memory;

#[cfg(test)]
pub(crate) use memory::MemorySecretStore;

#[cfg(target_os = "macos")]
mod keychain;

use crate::error::AppError;

/// Generic-password item on the macOS login Keychain.
pub const KEYCHAIN_SERVICE: &str = "weivgraph";
pub const KEYCHAIN_ACCOUNT: &str = "gemini-api-key";

pub trait SecretStore: Send + Sync {
    fn is_configured(&self) -> Result<bool, AppError>;
    fn set_api_key(&self, api_key: &str) -> Result<(), AppError>;
    fn clear_api_key(&self) -> Result<(), AppError>;
    /// Host-only read. Callers must not log, serialize, or return this value.
    fn api_key(&self) -> Result<Option<String>, AppError>;
}

#[cfg(target_os = "macos")]
pub fn platform_store() -> Box<dyn SecretStore> {
    Box::new(keychain::KeychainStore)
}

#[cfg(not(target_os = "macos"))]
pub fn platform_store() -> Box<dyn SecretStore> {
    Box::new(UnsupportedSecretStore)
}

/// Linux and other non-macOS builds. Every call fails the same way.
#[cfg(not(target_os = "macos"))]
pub struct UnsupportedSecretStore;

#[cfg(not(target_os = "macos"))]
fn unsupported() -> AppError {
    AppError::unsupported(format!(
        "Gemini API keys are stored in the macOS Keychain (service {KEYCHAIN_SERVICE}, account {KEYCHAIN_ACCOUNT}). This platform cannot store them."
    ))
}

#[cfg(not(target_os = "macos"))]
impl SecretStore for UnsupportedSecretStore {
    fn is_configured(&self) -> Result<bool, AppError> {
        Err(unsupported())
    }

    fn set_api_key(&self, _api_key: &str) -> Result<(), AppError> {
        Err(unsupported())
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        Err(unsupported())
    }

    fn api_key(&self) -> Result<Option<String>, AppError> {
        Err(unsupported())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    #[test]
    fn memory_store_round_trips_without_debug_leaking_the_key() {
        let store = memory::MemorySecretStore::new();
        assert!(!store.is_configured().unwrap());
        assert!(store.api_key().unwrap().is_none());
        store.clear_api_key().unwrap();

        store.set_api_key(FAKE_KEY).unwrap();
        assert!(store.is_configured().unwrap());
        assert_eq!(store.api_key().unwrap().as_deref(), Some(FAKE_KEY));
        store.set_api_key("replacement-gemini-key-01").unwrap();
        assert_eq!(
            store.api_key().unwrap().as_deref(),
            Some("replacement-gemini-key-01")
        );

        let rendered = format!("{store:?}");
        assert!(!rendered.contains(FAKE_KEY));
        assert!(!rendered.contains("replacement-gemini-key-01"));

        store.clear_api_key().unwrap();
        assert!(!store.is_configured().unwrap());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn platform_store_returns_unsupported_without_the_key() {
        let store = platform_store();
        for err in [
            store.is_configured().unwrap_err(),
            store.set_api_key(FAKE_KEY).unwrap_err(),
            store.clear_api_key().unwrap_err(),
            store.api_key().unwrap_err(),
        ] {
            assert_eq!(err.code, crate::error::AppErrorCode::Unsupported);
            assert!(err.message.contains("macOS Keychain"));
            assert!(!err.to_invoke_string().contains(FAKE_KEY));
        }
    }
}
