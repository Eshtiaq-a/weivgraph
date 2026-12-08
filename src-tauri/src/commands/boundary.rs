//! Commands named by `src/contracts/commands.ts` that this crate does not register.
//!
//! `ai_set_credential` accepts an API key once. The key is not written to SQLite,
//! logs, or an error message. `ai_analyze` accepts plain text and returns a
//! validated proposal. `ai_apply_proposal` and `ai_discard_proposal` stay
//! unregistered. `source_import` and `export_project` need filesystem ingress.

/// Invoke names registered in `lib.rs`.
#[cfg_attr(not(test), allow(dead_code))]
pub const REGISTERED_COMMANDS: &[&str] = &[
    "get_app_info",
    "project_create",
    "project_list",
    "project_open",
    "project_rename",
    "project_delete",
    "project_set_default_view",
    "graph_get",
    "graph_apply_patch",
    "graph_undo",
    "graph_redo",
    "source_create_note",
    "source_list",
    "source_delete",
    "ai_credentials_status",
    "ai_set_credential",
    "ai_clear_credential",
    "ai_test_connection",
    "ai_test_nim_connection",
    "ai_test_gemini_connection",
    "ai_get_settings",
    "ai_set_settings",
    "ai_analyze",
];

#[cfg_attr(not(test), allow(dead_code))]
pub const DEFERRED_COMMANDS: &[&str] = &[
    "source_import",
    "ai_apply_proposal",
    "ai_discard_proposal",
    "export_project",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyze_is_registered_and_apply_stays_deferred() {
        for name in [
            "ai_credentials_status",
            "ai_set_credential",
            "ai_clear_credential",
            "ai_test_connection",
            "ai_test_nim_connection",
            "ai_test_gemini_connection",
            "ai_get_settings",
            "ai_set_settings",
            "ai_analyze",
        ] {
            assert!(REGISTERED_COMMANDS.contains(&name), "{name} is registered");
        }
        for name in DEFERRED_COMMANDS {
            assert!(
                !REGISTERED_COMMANDS.contains(name),
                "{name} must stay unregistered"
            );
        }
        assert!(DEFERRED_COMMANDS.contains(&"ai_apply_proposal"));
    }
}
