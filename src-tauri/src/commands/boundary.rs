//! Commands named by `src/contracts/commands.ts` and registered in `lib.rs`.
//!
//! `ai_set_credential` accepts an API key once. The key is not written to SQLite,
//! logs, or an error message. `ai_apply_proposal`, `ai_discard_proposal`, and
//! `export_project` stay deferred.

/// Invoke names registered in `lib.rs` (matches `IMPLEMENTED_COMMANDS` in `src/contracts/commands.ts`).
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
    "source_import",
    "source_import_bytes",
    "source_pick_and_import",
    "capture_screenshot",
    "clipboard_read_input",
    "source_list",
    "source_preview",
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
    "ai_generate",
    "ai_assist",
    "export_save_image",
];

#[cfg_attr(not(test), allow(dead_code))]
pub const DEFERRED_COMMANDS: &[&str] =
    &["ai_apply_proposal", "ai_discard_proposal", "export_project"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_commands_match_typescript_contract_and_exclude_deferred() {
        for name in [
            "source_import_bytes",
            "source_pick_and_import",
            "capture_screenshot",
            "clipboard_read_input",
            "source_preview",
            "export_save_image",
            "ai_credentials_status",
            "ai_set_credential",
            "ai_clear_credential",
            "ai_test_connection",
            "ai_test_nim_connection",
            "ai_test_gemini_connection",
            "ai_get_settings",
            "ai_set_settings",
            "ai_analyze",
            "ai_generate",
            "ai_assist",
        ] {
            assert!(REGISTERED_COMMANDS.contains(&name), "{name} is registered");
        }
        for name in DEFERRED_COMMANDS {
            assert!(
                !REGISTERED_COMMANDS.contains(name),
                "{name} must stay unregistered"
            );
        }

        // Verify 1:1 alignment with IMPLEMENTED_COMMANDS in src/contracts/commands.ts
        let ts = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/contracts/commands.ts"
        ))
        .expect("read commands.ts");
        let start = ts
            .find("export const IMPLEMENTED_COMMANDS = [")
            .expect("IMPLEMENTED_COMMANDS start");
        let rest = &ts[start..];
        let end = rest.find("] as const").expect("IMPLEMENTED_COMMANDS end");
        let block = &rest[..end];
        let ts_commands: Vec<&str> = block
            .lines()
            .filter_map(|line| {
                let trimmed = line.trim();
                let inner = trimmed.strip_prefix('"')?;
                let end_quote = inner.find('"')?;
                Some(&inner[..end_quote])
            })
            .collect();
        assert_eq!(REGISTERED_COMMANDS, ts_commands.as_slice());
    }
}
