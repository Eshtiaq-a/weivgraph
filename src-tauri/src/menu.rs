//! Native macOS / desktop menu bar. Custom items emit `"menu"` events with
//! action strings matching `MENU_ACTIONS` in `src/contracts/assist.ts`.

#[cfg(desktop)]
use tauri::menu::{Menu, MenuBuilder, MenuItem, PredefinedMenuItem, SubmenuBuilder};
#[cfg(desktop)]
use tauri::{AppHandle, Runtime};

pub const KNOWN_MENU_ACTIONS: &[&str] = &[
    "new_project",
    "import_files",
    "capture_region",
    "capture_window",
    "paste_input",
    "quick_note",
    "export_image",
    "settings",
    "undo",
    "redo",
    "view_mind_map",
    "view_tree",
    "view_knowledge_graph",
    "view_concept_cards",
    "fit_view",
    "zoom_in",
    "zoom_out",
    "toggle_sidebar",
    "toggle_inspector",
    "command_menu",
    "auto_layout",
];

pub fn is_known_menu_action(id: &str) -> bool {
    KNOWN_MENU_ACTIONS.contains(&id)
}

#[cfg(desktop)]
fn item<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    label: &str,
    accelerator: &str,
) -> tauri::Result<MenuItem<R>> {
    debug_assert!(is_known_menu_action(id), "unrecognized menu action {id}");
    MenuItem::with_id(app, id, label, true, Some(accelerator))
}

#[cfg(desktop)]
pub fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let settings = item(app, "settings", "Settings…", "CmdOrCtrl+,")?;
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app_menu_builder = SubmenuBuilder::new(app, "WeivGraph")
        .item(&PredefinedMenuItem::about(
            app,
            Some("About WeivGraph"),
            None,
        )?)
        .separator()
        .item(&settings)
        .separator();

    #[cfg(target_os = "macos")]
    {
        app_menu_builder = app_menu_builder
            .item(&PredefinedMenuItem::services(app, None)?)
            .separator()
            .item(&PredefinedMenuItem::hide(app, None)?)
            .item(&PredefinedMenuItem::hide_others(app, None)?)
            .item(&PredefinedMenuItem::show_all(app, None)?)
            .separator();
    }

    let app_menu = app_menu_builder
        .item(&PredefinedMenuItem::quit(app, None)?)
        .build()?;

    let file_menu = SubmenuBuilder::new(app, "File")
        .item(&item(app, "new_project", "New Project", "CmdOrCtrl+N")?)
        .item(&item(app, "import_files", "Import Files…", "CmdOrCtrl+O")?)
        .item(&item(
            app,
            "capture_region",
            "Capture Region",
            "CmdOrCtrl+Shift+2",
        )?)
        .item(&item(
            app,
            "capture_window",
            "Capture Window",
            "CmdOrCtrl+Alt+2",
        )?)
        .item(&item(app, "quick_note", "Quick Note", "CmdOrCtrl+Shift+N")?)
        .separator()
        .item(&item(app, "export_image", "Export Image…", "CmdOrCtrl+E")?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(&item(app, "undo", "Undo", "CmdOrCtrl+Z")?)
        .item(&item(app, "redo", "Redo", "CmdOrCtrl+Shift+Z")?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, None)?)
        .item(&PredefinedMenuItem::copy(app, None)?)
        .item(&PredefinedMenuItem::paste(app, None)?)
        .item(&PredefinedMenuItem::select_all(app, None)?)
        .build()?;

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&item(app, "view_mind_map", "Mind Map", "CmdOrCtrl+1")?)
        .item(&item(app, "view_tree", "Tree", "CmdOrCtrl+2")?)
        .item(&item(
            app,
            "view_knowledge_graph",
            "Knowledge Graph",
            "CmdOrCtrl+3",
        )?)
        .item(&item(
            app,
            "view_concept_cards",
            "Concept Cards",
            "CmdOrCtrl+4",
        )?)
        .separator()
        .item(&item(app, "auto_layout", "Auto Layout", "CmdOrCtrl+L")?)
        .item(&item(app, "fit_view", "Fit to View", "CmdOrCtrl+0")?)
        .item(&item(app, "zoom_in", "Zoom In", "CmdOrCtrl+=")?)
        .item(&item(app, "zoom_out", "Zoom Out", "CmdOrCtrl+-")?)
        .separator()
        .item(&item(
            app,
            "toggle_sidebar",
            "Toggle Sidebar",
            "CmdOrCtrl+Alt+S",
        )?)
        .item(&item(
            app,
            "toggle_inspector",
            "Toggle Inspector",
            "CmdOrCtrl+Alt+I",
        )?)
        .item(&item(app, "command_menu", "Command Menu…", "CmdOrCtrl+K")?)
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .item(&PredefinedMenuItem::minimize(app, None)?)
        .item(&PredefinedMenuItem::maximize(app, None)?)
        .item(&PredefinedMenuItem::fullscreen(app, None)?)
        .build()?;

    MenuBuilder::new(app)
        .items(&[&app_menu, &file_menu, &edit_menu, &view_menu, &window_menu])
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_actions_match_contract() {
        for expected in [
            "settings",
            "new_project",
            "import_files",
            "capture_region",
            "capture_window",
            "quick_note",
            "export_image",
            "undo",
            "redo",
            "view_mind_map",
            "view_tree",
            "view_knowledge_graph",
            "view_concept_cards",
            "auto_layout",
            "fit_view",
            "zoom_in",
            "zoom_out",
            "toggle_sidebar",
            "toggle_inspector",
            "command_menu",
        ] {
            assert!(
                is_known_menu_action(expected),
                "missing menu action {expected}"
            );
        }
        assert!(!is_known_menu_action("unknown_action"));
    }
}
