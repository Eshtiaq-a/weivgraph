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
}
