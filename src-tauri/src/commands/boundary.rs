//! Commands named by `src/contracts/commands.ts` that this change does not register.
//!
//! `ai_set_credential` receives an API key on the IPC boundary in a later change.
//! This crate must not write that key to SQLite, logs, or an error message, and it
//! does not call Gemini or the macOS Keychain. `ai_analyze`, `ai_apply_proposal`,
//! and `ai_discard_proposal` stay unregistered until that HTTP work exists.
//! `source_import` and `export_project` need filesystem ingress and are also deferred.
//! There is no settings command: `projects.default_view` is the persisted setting.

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
];

#[cfg_attr(not(test), allow(dead_code))]
pub const DEFERRED_COMMANDS: &[&str] = &[
    "source_import",
    "ai_credentials_status",
    "ai_set_credential",
    "ai_clear_credential",
    "ai_analyze",
    "ai_apply_proposal",
    "ai_discard_proposal",
    "export_project",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_commands_stay_unregistered() {
        for name in DEFERRED_COMMANDS {
            assert!(
                !REGISTERED_COMMANDS.contains(name),
                "{name} must not be registered in this change"
            );
        }
        assert!(DEFERRED_COMMANDS.contains(&"ai_set_credential"));
        assert!(DEFERRED_COMMANDS.contains(&"ai_credentials_status"));
        assert!(DEFERRED_COMMANDS.contains(&"ai_clear_credential"));
    }
}
