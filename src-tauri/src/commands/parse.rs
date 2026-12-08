use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::AppError;
use crate::limits::char_len;

pub fn parse<T: DeserializeOwned>(value: Value) -> Result<T, AppError> {
    serde_json::from_value(value).map_err(|err| {
        let mut message = format!("invalid request: {err}");
        if char_len(&message) > 500 {
            message = message.chars().take(500).collect();
        }
        AppError::validation(message)
    })
}
