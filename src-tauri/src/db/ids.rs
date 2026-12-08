use crate::error::AppError;

pub fn check_uuid(value: &str, field: &str) -> Result<(), AppError> {
    if uuid::Uuid::parse_str(value).is_err() {
        return Err(AppError::validation(format!("{field} must be a UUID")));
    }
    Ok(())
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
