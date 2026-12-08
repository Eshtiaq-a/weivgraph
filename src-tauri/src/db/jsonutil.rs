use serde_json::{Map, Value};

use crate::error::AppError;
use crate::limits::{self, char_len};

pub fn parse_object(json: &str, column: &str) -> Result<Map<String, Value>, AppError> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(AppError::database(format!("{column} is not a JSON object"))),
    }
}

pub fn parse_string_array(json: &str, column: &str) -> Result<Vec<String>, AppError> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Array(items)) => items
            .into_iter()
            .map(|item| match item {
                Value::String(value) => Ok(value),
                _ => Err(AppError::database(format!(
                    "{column} must be a string array"
                ))),
            })
            .collect(),
        _ => Err(AppError::database(format!(
            "{column} must be a string array"
        ))),
    }
}

pub fn write_json(value: &impl serde::Serialize, column: &str) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|_| AppError::database(format!("{column} is not JSON-serializable")))
}

pub fn check_props(props: &Map<String, Value>) -> Result<(), AppError> {
    if props.len() > limits::PROPS_KEYS_MAX {
        return Err(AppError::validation(format!(
            "props accepts at most {} keys",
            limits::PROPS_KEYS_MAX
        )));
    }
    for key in props.keys() {
        let len = char_len(key);
        if !(1..=limits::PROPS_KEY_MAX).contains(&len) {
            return Err(AppError::validation(format!(
                "props keys must be 1 to {} characters",
                limits::PROPS_KEY_MAX
            )));
        }
    }
    let json = serde_json::to_string(props)
        .map_err(|_| AppError::validation("props are not JSON-serializable"))?;
    if json.len() > limits::PROPS_JSON_MAX_BYTES {
        return Err(AppError::validation(format!(
            "props JSON exceeds {} bytes",
            limits::PROPS_JSON_MAX_BYTES
        )));
    }
    Ok(())
}

pub fn check_source_ids(source_ids: &[String]) -> Result<(), AppError> {
    if source_ids.len() > limits::SOURCE_IDS_PER_ENTITY {
        return Err(AppError::validation(format!(
            "sourceIds accepts at most {} ids",
            limits::SOURCE_IDS_PER_ENTITY
        )));
    }
    for id in source_ids {
        super::ids::check_uuid(id, "sourceIds")?;
    }
    Ok(())
}

/// Credential-shaped keys must not land in generation history.
pub fn contains_credential_key(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, child)| {
            let lower = key.to_ascii_lowercase();
            matches!(
                lower.as_str(),
                "apikey"
                    | "api_key"
                    | "authorization"
                    | "x-goog-api-key"
                    | "access_token"
                    | "refresh_token"
            ) || contains_credential_key(child)
        }),
        Value::Array(items) => items.iter().any(contains_credential_key),
        _ => false,
    }
}

pub fn parse_json_value(text: &str, field: &str) -> Result<Value, AppError> {
    serde_json::from_str(text).map_err(|_| AppError::validation(format!("{field} must be JSON")))
}
