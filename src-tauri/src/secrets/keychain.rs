//! macOS login Keychain. This file is compiled only on macOS.

use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

use super::{SecretStore, KEYCHAIN_ACCOUNT, KEYCHAIN_SERVICE};
use crate::error::AppError;

/// `errSecItemNotFound`.
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

pub(crate) struct KeychainStore;

impl SecretStore for KeychainStore {
    fn is_configured(&self) -> Result<bool, AppError> {
        Ok(self.api_key()?.is_some())
    }

    fn set_api_key(&self, api_key: &str) -> Result<(), AppError> {
        set_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, api_key.as_bytes())
            .map_err(|err| keychain_error("write", err.code()))
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        match delete_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
            Ok(()) => Ok(()),
            Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            Err(err) => Err(keychain_error("delete", err.code())),
        }
    }

    fn api_key(&self) -> Result<Option<String>, AppError> {
        match get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
            Ok(bytes) => {
                let key = String::from_utf8(bytes)
                    .map_err(|_| AppError::io("Keychain item is not valid UTF-8"))?;
                Ok(Some(key))
            }
            Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(err) => Err(keychain_error("read", err.code())),
        }
    }
}

fn keychain_error(action: &str, status: i32) -> AppError {
    AppError::io(format!("Keychain {action} failed (status {status})"))
}
