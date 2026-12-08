//! Gemini API credential in the macOS Keychain.
//!
//! An empty key skips the write. Nothing here requires a keychain item to
//! already exist, and the key itself is never logged.
//!
//! IPC commands are not registered yet, so the host binary does not call
//! these functions. `cargo clippy --all-targets` still typechecks them, and
//! the macOS release workflow runs the tests below.
#![allow(dead_code)]

pub(crate) const SERVICE: &str = "com.weivgraph.app";
pub(crate) const ACCOUNT: &str = "gemini";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StoreOutcome {
    Stored,
    SkippedNoKey,
}

/// Whether a Gemini key is stored. The key bytes are not returned.
pub(crate) fn credential_status() -> Result<CredentialStatus, String> {
    read_status()
}

/// Store `key`. An empty key does not touch the keychain.
pub(crate) fn set_credential(key: &str) -> Result<StoreOutcome, String> {
    if key.is_empty() {
        return Ok(StoreOutcome::SkippedNoKey);
    }
    write_key(key)
}

/// Remove the stored Gemini key. Missing entries are success.
#[cfg(target_os = "macos")]
pub(crate) fn clear_credential() -> Result<(), String> {
    delete_key()
}

#[cfg(target_os = "macos")]
fn read_status() -> Result<CredentialStatus, String> {
    use security_framework::item::{ItemClass, ItemSearchOptions};

    let mut query = ItemSearchOptions::new();
    query
        .class(ItemClass::generic_password())
        .service(SERVICE)
        .account(ACCOUNT)
        .load_attributes(true)
        .skip_authenticated_items(true);

    match query.search() {
        Ok(items) => Ok(CredentialStatus {
            configured: !items.is_empty(),
        }),
        Err(err) if keychain_has_no_usable_item(err.code()) => {
            Ok(CredentialStatus { configured: false })
        }
        Err(err) => Err(format!("keychain read failed ({})", err.code())),
    }
}

#[cfg(not(target_os = "macos"))]
fn read_status() -> Result<CredentialStatus, String> {
    Ok(CredentialStatus { configured: false })
}

#[cfg(target_os = "macos")]
fn write_key(key: &str) -> Result<StoreOutcome, String> {
    security_framework::passwords::set_generic_password(SERVICE, ACCOUNT, key.as_bytes())
        .map_err(|err| format!("keychain write failed ({})", err.code()))?;
    Ok(StoreOutcome::Stored)
}

#[cfg(not(target_os = "macos"))]
fn write_key(_key: &str) -> Result<StoreOutcome, String> {
    Err("macOS Keychain is unavailable on this platform".to_string())
}

#[cfg(target_os = "macos")]
fn delete_key() -> Result<(), String> {
    use security_framework::passwords::delete_generic_password;

    match delete_generic_password(SERVICE, ACCOUNT) {
        Ok(()) => Ok(()),
        Err(err) if keychain_has_no_usable_item(err.code()) => Ok(()),
        Err(err) => Err(format!("keychain delete failed ({})", err.code())),
    }
}

/// Apple `OSStatus` values for "nothing to read or write".
#[cfg(target_os = "macos")]
fn keychain_has_no_usable_item(code: i32) -> bool {
    const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
    const ERR_SEC_NOT_AVAILABLE: i32 = -25291;
    const ERR_SEC_AUTH_FAILED: i32 = -25293;
    const ERR_SEC_USER_CANCELED: i32 = -128;
    const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25308;

    matches!(
        code,
        ERR_SEC_ITEM_NOT_FOUND
            | ERR_SEC_NOT_AVAILABLE
            | ERR_SEC_AUTH_FAILED
            | ERR_SEC_USER_CANCELED
            | ERR_SEC_INTERACTION_NOT_ALLOWED
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_live_write_when_no_key_is_available() {
        let provided = std::env::var("WEIVGRAPH_KEYCHAIN_TEST_KEY").unwrap_or_default();
        if provided.is_empty() {
            assert_eq!(
                set_credential("").expect("empty key"),
                StoreOutcome::SkippedNoKey
            );
        } else {
            #[cfg(target_os = "macos")]
            {
                assert_eq!(
                    set_credential(&provided).expect("store"),
                    StoreOutcome::Stored
                );
                assert!(credential_status().expect("status after store").configured);
                clear_credential().expect("clear test key");
            }
        }
    }

    #[test]
    fn credential_status_does_not_require_an_existing_item() {
        credential_status().expect("keychain status");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn non_macos_does_not_echo_a_rejected_key() {
        let key = "not-a-real-credential";
        let err = set_credential(key).expect_err("no keychain");
        assert!(!err.contains(key));
        assert!(err.contains("unavailable"));
    }
}
