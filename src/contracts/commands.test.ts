import { describe, expect, it } from "vitest";
import { analyzeResultSchema } from "./ai";
import {
  IMPLEMENTED_COMMANDS,
  TAURI_COMMANDS,
  analyzeImageRequestSchema,
  analyzeTextRequestSchema,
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
    ]);
    for (const name of IMPLEMENTED_COMMANDS) {
      expect(Object.values(TAURI_COMMANDS)).toContain(name);
    }
  });

  it("accepts a NIM or Gemini connection result and rejects an API key", () => {
    expect(
      connectionTestResultSchema.safeParse({
        ok: true,
        provider: "nim",
        model: "nvidia/nemotron-3-super-120b-a12b",
      }).success,
    ).toBe(true);
    expect(
      connectionTestResultSchema.safeParse({
        ok: true,
        provider: "gemini",
        model: "gemini-2.5-flash",
      }).success,
    ).toBe(true);
    expect(
      connectionTestResultSchema.safeParse({
        ok: true,
        provider: "gemini",
        model: "gemini-2.5-flash",
        apiKey: "test-gemini-key-not-real",
      }).success,
    ).toBe(false);
  });

  it("accepts plain text for analyze and rejects an API key on the graph", () => {
    expect(
      analyzeTextRequestSchema.safeParse({
        projectId: "11111111-1111-4111-8111-111111111111",
        text: "Chlorophyll captures light.",
      }).success,
    ).toBe(true);
    expect(
      analyzeTextRequestSchema.safeParse({
        projectId: "11111111-1111-4111-8111-111111111111",
        text: "Chlorophyll captures light.",
        apiKey: "test-gemini-key-not-real",
      }).success,
    ).toBe(false);
    expect(
      analyzeImageRequestSchema.safeParse({
        projectId: "11111111-1111-4111-8111-111111111111",
        sourceId: "22222222-2222-4222-8222-222222222222",
      }).success,
    ).toBe(true);
    expect(
      analyzeImageRequestSchema.safeParse({
        projectId: "11111111-1111-4111-8111-111111111111",
        sourceId: "22222222-2222-4222-8222-222222222222",
        text: "Chlorophyll captures light.",
      }).success,
    ).toBe(false);

    const proposal = {
      nodes: [],
      edges: [],
      removedNodeIds: [],
      removedEdgeIds: [],
      notes: null,
    };
    const result = {
      proposalId: "22222222-2222-4222-8222-222222222222",
      projectId: "11111111-1111-4111-8111-111111111111",
      provider: "gemini",
      model: "gemini-2.5-flash",
      proposal,
      warnings: [],
    };
    expect(analyzeResultSchema.safeParse(result).success).toBe(true);
    expect(
      analyzeResultSchema.safeParse({
        ...result,
        model: "nvidia/nemotron-3.5-super-vl-120b-a12b",
      }).success,
    ).toBe(true);
    expect(
      analyzeResultSchema.safeParse({
        ...result,
        apiKey: "test-gemini-key-not-real",
      }).success,
    ).toBe(false);
    expect(
      analyzeResultSchema.safeParse({
        ...result,
        proposal: {
          ...proposal,
          nodes: [
            { tempId: "tmp_a", label: "A", kind: "concept", position: { x: 1, y: 2 } },
          ],
        },
      }).success,
    ).toBe(false);
  });
});
