//! NIM and Gemini API key storage.
//!
//! macOS writes two login-Keychain items. Other platforms return `unsupported`.
//! There is no file, Secret Service, or environment-variable store.
//! Keys must not be logged, returned to the webview, or written to SQLite.

#[cfg(test)]
mod memory;

#[cfg(test)]
pub(crate) use memory::MemorySecretStore;

#[cfg(target_os = "macos")]
mod keychain;

#[cfg(target_os = "windows")]
mod windows_cred;

use crate::error::AppError;

/// Generic-password items on the macOS login Keychain.
pub const KEYCHAIN_SERVICE: &str = "weivgraph";
pub const NIM_KEYCHAIN_ACCOUNT: &str = "nim-api-key";
pub const GEMINI_KEYCHAIN_ACCOUNT: &str = "gemini-api-key";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialSlot {
    Nim,
    Gemini,
}

impl CredentialSlot {
    pub fn account(self) -> &'static str {
        match self {
            Self::Nim => NIM_KEYCHAIN_ACCOUNT,
            Self::Gemini => GEMINI_KEYCHAIN_ACCOUNT,
        }
    }
}

pub trait SecretStore: Send + Sync {
    fn set_api_key(&self, slot: CredentialSlot, api_key: &str) -> Result<(), AppError>;
    fn clear_api_key(&self, slot: CredentialSlot) -> Result<(), AppError>;
    /// Host-only read. Callers must not log, serialize, or return this value.
    fn api_key(&self, slot: CredentialSlot) -> Result<Option<String>, AppError>;
}

#[cfg(target_os = "macos")]
pub fn platform_store() -> Box<dyn SecretStore> {
    Box::new(keychain::KeychainStore)
}

#[cfg(target_os = "windows")]
pub fn platform_store() -> Box<dyn SecretStore> {
    Box::new(windows_cred::WindowsDpapiStore)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn platform_store() -> Box<dyn SecretStore> {
    Box::new(UnsupportedSecretStore)
}

/// Linux and other unsupported platforms. Every call fails the same way.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub struct UnsupportedSecretStore;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn unsupported() -> AppError {
    AppError::unsupported(format!(
        "NIM and Gemini API keys are stored in the OS credential store (service {KEYCHAIN_SERVICE}, accounts {} and {}). This platform cannot store them.",
        CredentialSlot::Nim.account(),
        CredentialSlot::Gemini.account()
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl SecretStore for UnsupportedSecretStore {
    fn set_api_key(&self, _slot: CredentialSlot, _api_key: &str) -> Result<(), AppError> {
        Err(unsupported())
    }

    fn clear_api_key(&self, _slot: CredentialSlot) -> Result<(), AppError> {
        Err(unsupported())
    }

    fn api_key(&self, _slot: CredentialSlot) -> Result<Option<String>, AppError> {
        Err(unsupported())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_KEY: &str = "test-gemini-key-not-real";

    #[test]
    fn memory_store_keeps_nim_and_gemini_keys_apart() {
        let store = memory::MemorySecretStore::new();
        assert!(store.api_key(CredentialSlot::Nim).unwrap().is_none());
        assert!(store.api_key(CredentialSlot::Gemini).unwrap().is_none());
        store.clear_api_key(CredentialSlot::Gemini).unwrap();

        store.set_api_key(CredentialSlot::Gemini, FAKE_KEY).unwrap();
        store
            .set_api_key(CredentialSlot::Nim, "nvapi-test-key-not-real")
            .unwrap();
        assert_eq!(
            store.api_key(CredentialSlot::Gemini).unwrap().as_deref(),
            Some(FAKE_KEY)
        );
        assert_eq!(
            store.api_key(CredentialSlot::Nim).unwrap().as_deref(),
            Some("nvapi-test-key-not-real")
        );

        let rendered = format!("{store:?}");
        assert!(!rendered.contains(FAKE_KEY));
        assert!(!rendered.contains("nvapi-test-key-not-real"));

        store.clear_api_key(CredentialSlot::Gemini).unwrap();
        assert!(store.api_key(CredentialSlot::Gemini).unwrap().is_none());
        assert!(store.api_key(CredentialSlot::Nim).unwrap().is_some());
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[test]
    fn platform_store_returns_unsupported_without_the_key() {
        let store = platform_store();
        for err in [
            store
                .set_api_key(CredentialSlot::Nim, FAKE_KEY)
                .unwrap_err(),
            store.clear_api_key(CredentialSlot::Gemini).unwrap_err(),
            store.api_key(CredentialSlot::Nim).unwrap_err(),
        ] {
            assert_eq!(err.code, crate::error::AppErrorCode::Unsupported);
            assert!(err.message.contains("OS credential store"));
            assert!(!err.to_invoke_string().contains(FAKE_KEY));
        }
    }

    #[test]
    fn skips_live_write_when_no_key_is_available() {
        let provided = std::env::var("WEIVGRAPH_KEYCHAIN_TEST_KEY").unwrap_or_default();
        if provided.is_empty() {
            #[cfg(target_os = "macos")]
            {
                match keychain::KeychainStore.api_key(CredentialSlot::Gemini) {
                    Ok(value) => drop(value),
                    Err(err) => {
                        assert!(err.message.contains("Keychain read failed"));
                    }
                }
            }
            #[cfg(target_os = "windows")]
            {
                let _ = platform_store().api_key(CredentialSlot::Gemini);
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                let err = platform_store()
                    .set_api_key(CredentialSlot::Gemini, "")
                    .expect_err("no keychain");
                assert_eq!(err.code, crate::error::AppErrorCode::Unsupported);
            }
        } else {
            #[cfg(target_os = "macos")]
            {
                let store = keychain::KeychainStore;
                store
                    .set_api_key(CredentialSlot::Gemini, &provided)
                    .expect("store");
                assert!(store
                    .api_key(CredentialSlot::Gemini)
                    .expect("read")
                    .is_some());
                store.clear_api_key(CredentialSlot::Gemini).expect("clear");
            }
        }
    }
}
