import { invoke } from "@tauri-apps/api/core";
import type { ZodType, ZodTypeDef } from "zod";
import { z } from "zod";
import {
  aiSettingsSchema,
  credentialClearedResultSchema,
  credentialSetResultSchema,
  credentialsStatusSchema,
  deletedResultSchema,
  graphResultSchema,
  projectListResponseSchema,
  projectOpenResponseSchema,
  projectResponseSchema,
  sourceListResponseSchema,
} from "@/contracts/commands";
import {
  aiAssistResultSchema,
  aiProposalOutcomeSchema,
  captureScreenshotResultSchema,
  clipboardInputResultSchema,
  exportSaveImageResultSchema,
  sourcePreviewResultSchema,
  type AiAssistRequest,
  type AiGenerateRequest,
  type CaptureMode,
} from "@/contracts/assist";
import { WeivGraphError, parseCommandError } from "@/contracts/errors";
import { ingestionResultSchema } from "@/contracts/ingestion";
import type { AiProviderId } from "@/contracts/ai";
import { knowledgeGraphSchema, type GraphPatch, type ViewMode } from "@/domain/graph";
import { appInfoSchema } from "@/types/ipc";

/**
 * Typed, validated wrappers around every Tauri command.
 * React components call these; they never call `invoke` directly.
 * Every response is parsed with Zod, and every rejection becomes a `WeivGraphError`.
 */

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(
  command: string,
  schema: ZodType<T, ZodTypeDef, unknown>,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!isTauri()) {
    throw new WeivGraphError({
      code: "unsupported",
      message: "WeivGraph's native backend is unavailable. Run the app with `pnpm tauri dev`.",
      details: null,
    });
  }
  let raw: unknown;
  try {
    raw = await invoke<unknown>(command, args);
  } catch (caught) {
    throw new WeivGraphError(parseCommandError(caught));
  }
  const parsed = schema.safeParse(raw);
  if (!parsed.success) {
    throw new WeivGraphError({
      code: "invariant",
      message: `Unexpected response from ${command}: ${parsed.error.issues[0]?.message ?? "invalid"}`,
      details: null,
    });
  }
  return parsed.data;
}

/** Rust commands take a single `request: Value` argument. */
const req = (request: Record<string, unknown>) => ({ request });

const ingestionList = z.array(ingestionResultSchema);
const connectionSchema = z
  .object({ ok: z.literal(true), provider: z.enum(["nim", "gemini"]), model: z.string() })
  .strict();

export const api = {
  appInfo: () => call("get_app_info", appInfoSchema),

  // projects
  listProjects: () => call("project_list", projectListResponseSchema),
  createProject: (name: string) => call("project_create", projectResponseSchema, req({ name })),
  openProject: (projectId: string) =>
    call("project_open", projectOpenResponseSchema, req({ projectId })),
  renameProject: (projectId: string, name: string) =>
    call("project_rename", projectResponseSchema, req({ projectId, name })),
  deleteProject: (projectId: string) =>
    call("project_delete", deletedResultSchema, req({ projectId })),
  setDefaultView: (projectId: string, viewMode: ViewMode) =>
    call("project_set_default_view", projectResponseSchema, req({ projectId, viewMode })),

  // graph
  getGraph: (projectId: string) => call("graph_get", knowledgeGraphSchema, req({ projectId })),
  applyPatch: (patch: GraphPatch) => call("graph_apply_patch", graphResultSchema, req({ patch })),

  // sources
  createNote: (projectId: string, title: string, text: string) =>
    call("source_create_note", ingestionResultSchema, req({ projectId, title, text })),
  importPaths: (projectId: string, paths: string[]) =>
    call("source_import", ingestionList, req({ projectId, paths })),
  importBytes: (projectId: string, fileName: string, dataBase64: string) =>
    call("source_import_bytes", ingestionResultSchema, req({ projectId, fileName, dataBase64 })),
  pickAndImport: (projectId: string) =>
    call("source_pick_and_import", ingestionList, req({ projectId })),
  captureScreenshot: (projectId: string, mode: CaptureMode) =>
    call("capture_screenshot", captureScreenshotResultSchema, req({ projectId, mode })),
  readClipboardInput: (projectId: string) =>
    call("clipboard_read_input", clipboardInputResultSchema, req({ projectId })),
  listSources: (projectId: string) =>
    call("source_list", sourceListResponseSchema, req({ projectId })),
  previewSource: (sourceId: string) =>
    call("source_preview", sourcePreviewResultSchema, req({ sourceId })),
  deleteSource: (sourceId: string) =>
    call("source_delete", deletedResultSchema, req({ sourceId })),

  // AI configuration
  credentialsStatus: () => call("ai_credentials_status", credentialsStatusSchema),
  setCredential: (provider: AiProviderId, apiKey: string) =>
    call("ai_set_credential", credentialSetResultSchema, req({ provider, apiKey })),
  clearCredential: (provider: AiProviderId) =>
    call("ai_clear_credential", credentialClearedResultSchema, req({ provider })),
  testConnection: (provider: AiProviderId) =>
    call(
      provider === "nim" ? "ai_test_nim_connection" : "ai_test_gemini_connection",
      connectionSchema,
    ),
  getAiSettings: () => call("ai_get_settings", aiSettingsSchema),
  setAiSettings: (patch: Partial<z.infer<typeof aiSettingsSchema>>) =>
    call("ai_set_settings", aiSettingsSchema, req(patch)),

  // AI work
  generate: (request: AiGenerateRequest) =>
    call("ai_generate", aiProposalOutcomeSchema, req(request as Record<string, unknown>)),
  assist: (request: AiAssistRequest) =>
    call("ai_assist", aiAssistResultSchema, req(request as Record<string, unknown>)),

  // export
  saveImage: (suggestedName: string, format: "png" | "svg", dataBase64: string) =>
    call(
      "export_save_image",
      exportSaveImageResultSchema,
      req({ suggestedName, format, dataBase64 }),
    ),
};

export type Api = typeof api;

/** Human-readable message for any thrown value. */
export function errorMessage(caught: unknown): string {
  return parseCommandError(caught).message;
}
