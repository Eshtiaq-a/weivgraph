use serde::{Deserialize, Serialize};

/// Wire codes shared with `src/contracts/errors.ts`.
/// `snake_case` is the IPC spelling (`not_found`, not `notFound`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppErrorCode {
    Validation,
    NotFound,
    Conflict,
    Unauthorized,
    Unconfigured,
    Network,
    Provider,
    Cancelled,
    Io,
    Database,
    Invariant,
    Unsupported,
    Internal,
}

/// Structured command failure. Serialize this to a string when rejecting an invoke.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl AppError {
    pub fn new(code: AppErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Validation, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::NotFound, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Conflict, message)
    }

    pub fn invariant(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Invariant, message)
    }

    pub fn database(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Database, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Io, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Unsupported, message)
    }

    pub fn unconfigured(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Unconfigured, message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Unauthorized, message)
    }

    pub fn network(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Network, message)
    }

    pub fn provider(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Provider, message)
    }

    /// Rejection string for a Tauri invoke. `details` is omitted when it is null.
    pub fn to_invoke_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            "{\"code\":\"internal\",\"message\":\"failed to serialize error\"}".to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_not_found_without_details() {
        let err = AppError::new(AppErrorCode::NotFound, "missing project");
        let json = serde_json::to_value(&err).expect("serialize");
        assert_eq!(json["code"], "not_found");
        assert_eq!(json["message"], "missing project");
        assert!(json.get("details").is_none());
    }

    #[test]
    fn round_trips_validation_error() {
        let err = AppError {
            code: AppErrorCode::Validation,
            message: "empty label".to_string(),
            details: Some(serde_json::json!({ "path": "nodes.0.label" })),
        };
        let text = serde_json::to_string(&err).expect("serialize");
        let parsed: AppError = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(parsed, err);
    }

    #[test]
    fn serializes_provider_codes() {
        assert_eq!(
            AppError::unauthorized("Gemini rejected the API key").to_invoke_string(),
            "{\"code\":\"unauthorized\",\"message\":\"Gemini rejected the API key\"}"
        );
        assert!(AppError::network("offline")
            .to_invoke_string()
            .contains("\"code\":\"network\""));
        assert!(AppError::provider("invalid graph")
            .to_invoke_string()
            .contains("\"code\":\"provider\""));
        assert!(AppError::unconfigured("missing key")
            .to_invoke_string()
            .contains("\"code\":\"unconfigured\""));
    }
}
