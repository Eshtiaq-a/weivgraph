import { describe, expect, it } from "vitest";
import { IMPLEMENTED_COMMANDS, TAURI_COMMANDS, commandNamesMatchMap } from "./commands";

describe("Tauri command catalog", () => {
  it("stays aligned with the command map", () => {
    expect(commandNamesMatchMap).toEqual([true, true]);
  });

  it("lists the commands registered in src-tauri", () => {
    expect([...IMPLEMENTED_COMMANDS]).toEqual([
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
    ]);
    for (const name of IMPLEMENTED_COMMANDS) {
      expect(Object.values(TAURI_COMMANDS)).toContain(name);
    }
  });
});
