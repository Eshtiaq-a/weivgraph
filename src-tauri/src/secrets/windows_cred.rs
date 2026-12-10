//! Windows DPAPI (`DataProtectionScope::CurrentUser`) credential storage.
//! Encrypts NIM and Gemini API keys to the current Windows user account and
//! stores the opaque DPAPI ciphertext in `%LOCALAPPDATA%\WeivGraph\secrets\`.
//! Keys are passed over stdin (never in command-line arguments or logs).

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::error::AppError;

use super::{CredentialSlot, SecretStore};

pub struct WindowsDpapiStore;

fn secret_path(slot: CredentialSlot) -> Result<PathBuf, AppError> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .ok_or_else(|| AppError::io("LOCALAPPDATA environment variable is not set"))?;
    let dir = base.join("WeivGraph").join("secrets");
    std::fs::create_dir_all(&dir)
        .map_err(|err| AppError::io(format!("failed to create secrets directory: {err}")))?;
    Ok(dir.join(format!("{}.dpapi", slot.account())))
}

impl SecretStore for WindowsDpapiStore {
    fn set_api_key(&self, slot: CredentialSlot, api_key: &str) -> Result<(), AppError> {
        let path = secret_path(slot)?;
        let script = r#"
Add-Type -AssemblyName System.Security
$plain = [Console]::In.ReadToEnd()
$bytes = [System.Text.Encoding]::UTF8.GetBytes($plain)
$enc = [System.Security.Cryptography.ProtectedData]::Protect($bytes, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser)
[System.IO.File]::WriteAllBytes($env:WEIVGRAPH_SECRET_PATH, $enc)
"#;
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("WEIVGRAPH_SECRET_PATH", &path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| AppError::io(format!("failed to start Windows DPAPI helper: {err}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(api_key.as_bytes())
                .map_err(|err| AppError::io(format!("failed to pipe secret to DPAPI: {err}")))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|err| AppError::io(format!("Windows DPAPI helper failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::io("Windows DPAPI failed to encrypt API key"));
        }
        Ok(())
    }

    fn clear_api_key(&self, slot: CredentialSlot) -> Result<(), AppError> {
        let path = secret_path(slot)?;
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|err| AppError::io(format!("failed to remove secret file: {err}")))?;
        }
        Ok(())
    }

    fn api_key(&self, slot: CredentialSlot) -> Result<Option<String>, AppError> {
        let path = secret_path(slot)?;
        if !path.is_file() {
            return Ok(None);
        }
        let script = r#"
Add-Type -AssemblyName System.Security
$enc = [System.IO.File]::ReadAllBytes($env:WEIVGRAPH_SECRET_PATH)
$bytes = [System.Security.Cryptography.ProtectedData]::Unprotect($enc, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser)
[Console]::Out.Write([System.Text.Encoding]::UTF8.GetString($bytes))
"#;
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("WEIVGRAPH_SECRET_PATH", &path)
            .output()
            .map_err(|err| AppError::io(format!("failed to read Windows DPAPI secret: {err}")))?;
        if !output.status.success() {
            return Err(AppError::io("Windows DPAPI failed to decrypt API key"));
        }
        let key = String::from_utf8(output.stdout)
            .map_err(|_| AppError::io("decrypted API key is not valid UTF-8"))?;
        let trimmed = key.trim().to_string();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed))
        }
    }
}
