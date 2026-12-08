//! In-memory stand-in compiled only for tests. It is not a credential store.

use std::fmt;
use std::sync::Mutex;

use super::{CredentialSlot, SecretStore};
use crate::error::AppError;

pub(crate) struct MemorySecretStore {
    nim: Mutex<Option<String>>,
    gemini: Mutex<Option<String>>,
}

impl MemorySecretStore {
    pub(crate) fn new() -> Self {
        Self {
            nim: Mutex::new(None),
            gemini: Mutex::new(None),
        }
    }

    fn slot(&self, slot: CredentialSlot) -> &Mutex<Option<String>> {
        match slot {
            CredentialSlot::Nim => &self.nim,
            CredentialSlot::Gemini => &self.gemini,
        }
    }

    fn lock(&self, slot: CredentialSlot) -> std::sync::MutexGuard<'_, Option<String>> {
        self.slot(slot)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SecretStore for MemorySecretStore {
    fn set_api_key(&self, slot: CredentialSlot, api_key: &str) -> Result<(), AppError> {
        *self.lock(slot) = Some(api_key.to_string());
        Ok(())
    }

    fn clear_api_key(&self, slot: CredentialSlot) -> Result<(), AppError> {
        *self.lock(slot) = None;
        Ok(())
    }

    fn api_key(&self, slot: CredentialSlot) -> Result<Option<String>, AppError> {
        Ok(self.lock(slot).clone())
    }
}

impl fmt::Debug for MemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemorySecretStore")
            .field("nim_configured", &self.lock(CredentialSlot::Nim).is_some())
            .field(
                "gemini_configured",
                &self.lock(CredentialSlot::Gemini).is_some(),
            )
            .finish()
    }
}
