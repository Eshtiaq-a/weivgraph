use serde::Serialize;

/// Basic host identity returned to the renderer.
/// Keep this free of secrets — credentials never cross into the frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
}

#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo {
        name: "WeivGraph".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_has_name_and_version() {
        let info = get_app_info();
        assert_eq!(info.name, "WeivGraph");
        assert!(!info.version.is_empty());
        assert!(!info.platform.is_empty());
    }
}
