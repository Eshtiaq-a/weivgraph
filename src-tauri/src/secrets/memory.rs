//! In-memory stand-in compiled only for tests. It is not a credential store.

use std::fmt;
use std::sync::Mutex;

use super::SecretStore;
use crate::error::AppError;

pub(crate) struct MemorySecretStore {
    key: Mutex<Option<String>>,
}

impl MemorySecretStore {
    pub(crate) fn new() -> Self {
        Self {
            key: Mutex::new(None),
        }
    }
}

impl SecretStore for MemorySecretStore {
    fn is_configured(&self) -> Result<bool, AppError> {
        Ok(self.api_key()?.is_some())
    }

    fn set_api_key(&self, api_key: &str) -> Result<(), AppError> {
        *self.lock() = Some(api_key.to_string());
        Ok(())
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        *self.lock() = None;
        Ok(())
    }

    fn api_key(&self) -> Result<Option<String>, AppError> {
        Ok(self.lock().clone())
    }
}

impl fmt::Debug for MemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let configured = self.lock().is_some();
        f.debug_struct("MemorySecretStore")
            .field("configured", &configured)
            .finish()
    }
}

impl MemorySecretStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.key
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
