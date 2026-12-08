use crate::error::AppError;
use chrono::{DateTime, SecondsFormat, Utc};

/// UTC timestamp stored in SQLite and returned on the IPC boundary.
/// Zod accepts an ISO-8601 string that includes an offset (`Z` or `±hh:mm`).
pub fn now_timestamp() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_timestamp(value: &str) -> Result<(), AppError> {
    if DateTime::parse_from_rfc3339(value).is_err() || !value.contains('T') {
        return Err(AppError::validation(
            "timestamp must be ISO-8601 with an offset",
        ));
    }
    Ok(())
}
