import { describe, expect, it } from "vitest";
import {
  IMPLEMENTED_COMMANDS,
  TAURI_COMMANDS,
  commandNamesMatchMap,
  connectionTestResultSchema,
} from "./commands";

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
      "ai_test_connection",
    ]);
    for (const name of IMPLEMENTED_COMMANDS) {
      expect(Object.values(TAURI_COMMANDS)).toContain(name);
    }
  });

  it("rejects an API key on the connection test result", () => {
    const result = connectionTestResultSchema.safeParse({
      ok: true,
      provider: "gemini",
      model: "gemini-2.5-flash",
      apiKey: "test-gemini-key-not-real",
    });
    expect(result.success).toBe(false);
  });
});
