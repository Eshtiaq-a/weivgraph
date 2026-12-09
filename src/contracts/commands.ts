import { z } from "zod";
import { graphPatchSchema, knowledgeGraphSchema, viewModeSchema } from "@/domain/graph";
import type { KnowledgeGraph } from "@/domain/graph";
import { LIMITS } from "@/domain/limits";
import {
  projectSchema,
  projectSnapshotSchema,
  projectSummarySchema,
  sourceSchema,
} from "@/domain/project";
import type { Project, ProjectSnapshot, ProjectSummary, Source } from "@/domain/project";
import type { AppInfo } from "@/types/ipc";
import {
  analyzeRequestSchema,
  analyzeResultSchema,
  aiProviderSchema,
} from "@/contracts/ai";
import type { AnalyzeResult } from "@/contracts/ai";
import {
  aiAssistRequestSchema,
  aiAssistResultSchema,
  aiGenerateRequestSchema,
  aiProposalOutcomeSchema,
  captureScreenshotRequestSchema,
  captureScreenshotResultSchema,
  clipboardInputResultSchema,
  clipboardReadInputRequestSchema,
  engineModeSchema,
  exportSaveImageRequestSchema,
  exportSaveImageResultSchema,
  sourceImportBytesRequestSchema,
  sourcePickAndImportRequestSchema,
  sourcePreviewRequestSchema,
  sourcePreviewResultSchema,
} from "@/contracts/assist";
import { exportRequestSchema, exportResultSchema } from "@/contracts/export";
import type { ExportRequest, ExportResult } from "@/contracts/export";
import { ingestionResultSchema } from "@/contracts/ingestion";
import type { IngestionResult } from "@/contracts/ingestion";

/**
 * Tauri command catalog. `IMPLEMENTED_COMMANDS` is what Rust registers.
 * Do not invent alternate names or payload fields.
 *
 * Failures reject with `JSON.stringify(AppError)` from `src/contracts/errors.ts`.
 * `ai_set_credential.apiKey` crosses IPC once and must not be stored, logged, or echoed.
 */

export const TAURI_COMMANDS = {
  getAppInfo: "get_app_info",
  projectCreate: "project_create",
  projectList: "project_list",
  projectOpen: "project_open",
  projectRename: "project_rename",
  projectDelete: "project_delete",
  projectSetDefaultView: "project_set_default_view",
  graphGet: "graph_get",
  graphApplyPatch: "graph_apply_patch",
  graphUndo: "graph_undo",
  graphRedo: "graph_redo",
  sourceCreateNote: "source_create_note",
  sourceImport: "source_import",
  sourceImportBytes: "source_import_bytes",
  sourcePickAndImport: "source_pick_and_import",
  captureScreenshot: "capture_screenshot",
  clipboardReadInput: "clipboard_read_input",
  sourceList: "source_list",
  sourcePreview: "source_preview",
  sourceDelete: "source_delete",
  aiCredentialsStatus: "ai_credentials_status",
  aiSetCredential: "ai_set_credential",
  aiClearCredential: "ai_clear_credential",
  aiTestConnection: "ai_test_connection",
  aiTestNimConnection: "ai_test_nim_connection",
  aiTestGeminiConnection: "ai_test_gemini_connection",
  aiGetSettings: "ai_get_settings",
  aiSetSettings: "ai_set_settings",
  aiAnalyze: "ai_analyze",
  aiGenerate: "ai_generate",
  aiAssist: "ai_assist",
  aiApplyProposal: "ai_apply_proposal",
  aiDiscardProposal: "ai_discard_proposal",
  exportSaveImage: "export_save_image",
  exportProject: "export_project",
} as const;

export type TauriCommandName = (typeof TAURI_COMMANDS)[keyof typeof TAURI_COMMANDS];

/** Commands that exist in `src-tauri` today. */
export const IMPLEMENTED_COMMANDS = [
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
] as const satisfies readonly TauriCommandName[];

export const projectIdRequestSchema = z.object({ projectId: z.string().uuid() }).strict();
export const sourceIdRequestSchema = z.object({ sourceId: z.string().uuid() }).strict();

export const projectCreateRequestSchema = z
  .object({ name: z.string().trim().min(1).max(LIMITS.projectNameMax) })
  .strict();

export const projectRenameRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    name: z.string().trim().min(1).max(LIMITS.projectNameMax),
  })
  .strict();

export const projectSetDefaultViewRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    viewMode: viewModeSchema,
  })
  .strict();

export const graphApplyPatchRequestSchema = z
  .object({ patch: graphPatchSchema })
  .strict();
export const graphResultSchema = z.object({ graph: knowledgeGraphSchema }).strict();

export const sourceCreateNoteRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    title: z.string().trim().min(1).max(LIMITS.noteTitleMax),
    text: z.string().max(LIMITS.maxExtractCharsPerSource),
  })
  .strict();

export const sourceImportRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    paths: z.array(z.string().min(1).max(4_096)).min(1).max(LIMITS.maxImportFiles),
  })
  .strict();

export const aiApplyProposalRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    proposalId: z.string().uuid(),
  })
  .strict();

export const aiDiscardProposalRequestSchema = z
  .object({ proposalId: z.string().uuid() })
  .strict();

export const deletedResultSchema = z.object({ deleted: z.literal(true) }).strict();
export const discardedResultSchema = z.object({ discarded: z.literal(true) }).strict();

export const keyStatusSchema = z
  .object({
    configured: z.boolean(),
    keySuffix: z.string().length(4).nullable(),
  })
  .strict();

export const credentialsStatusSchema = z
  .object({
    primary: aiProviderSchema,
    fallback: z.boolean(),
    nim: keyStatusSchema,
    gemini: keyStatusSchema,
  })
  .strict();

export const credentialSetResultSchema = z
  .object({ configured: z.literal(true), provider: aiProviderSchema })
  .strict();
export const credentialClearedResultSchema = z
  .object({ configured: z.literal(false), provider: aiProviderSchema })
  .strict();

export const aiSetCredentialRequestSchema = z
  .object({
    provider: aiProviderSchema,
    apiKey: z.string().min(10).max(512),
  })
  .strict();

export const aiClearCredentialRequestSchema = z
  .object({ provider: aiProviderSchema })
  .strict();

export const connectionTestResultSchema = z
  .object({
    ok: z.literal(true),
    provider: aiProviderSchema,
    model: z.string().min(1).max(200),
  })
  .strict();

export const aiSettingsSchema = z
  .object({
    engineMode: engineModeSchema.default("local"),
    primary: aiProviderSchema,
    fallback: z.boolean(),
    nimBaseUrl: z.string().min(1).max(2_048),
    nimTextModel: z.string().min(1).max(200),
    nimVisionModel: z.string().min(1).max(200),
    geminiTextModel: z.string().min(1).max(200),
    geminiVisionModel: z.string().min(1).max(200),
  })
  .strict();

export const aiSetSettingsRequestSchema = aiSettingsSchema
  .partial()
  .strict()
  .refine((patch) => Object.keys(patch).length > 0, {
    message: "settings patch is empty",
  });

/** Plain-text analyze. Source-id packing stays on `analyzeRequestSchema`. */
export const analyzeTextRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    text: z.string().trim().min(1).max(LIMITS.maxAnalyzeContextChars),
  })
  .strict();

/** One ready image source. The host makes one vision call and does not store the proposal. */
export const analyzeImageRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    sourceId: z.string().uuid(),
  })
  .strict();

export const analyzeCommandRequestSchema = z.union([
  analyzeTextRequestSchema,
  analyzeImageRequestSchema,
]);

export const projectResponseSchema = projectSchema;
export const projectListResponseSchema = z.array(projectSummarySchema);
export const projectOpenResponseSchema = projectSnapshotSchema;
export const sourceListResponseSchema = z.array(sourceSchema);
export const ingestionListResponseSchema = z.array(ingestionResultSchema);
export const analyzeRequestResponseSchema = analyzeRequestSchema;
export const analyzeResultResponseSchema = analyzeResultSchema;
export const exportRequestResponseSchema = exportRequestSchema;
export const exportResultResponseSchema = exportResultSchema;

export interface CommandMap {
  get_app_info: { request: Record<string, never>; response: AppInfo };
  project_create: {
    request: z.infer<typeof projectCreateRequestSchema>;
    response: Project;
  };
  project_list: { request: Record<string, never>; response: ProjectSummary[] };
  project_open: {
    request: z.infer<typeof projectIdRequestSchema>;
    response: ProjectSnapshot;
  };
  project_rename: {
    request: z.infer<typeof projectRenameRequestSchema>;
    response: Project;
  };
  project_delete: {
    request: z.infer<typeof projectIdRequestSchema>;
    response: z.infer<typeof deletedResultSchema>;
  };
  project_set_default_view: {
    request: z.infer<typeof projectSetDefaultViewRequestSchema>;
    response: Project;
  };
  graph_get: {
    request: z.infer<typeof projectIdRequestSchema>;
    response: KnowledgeGraph;
  };
  graph_apply_patch: {
    request: z.infer<typeof graphApplyPatchRequestSchema>;
    response: z.infer<typeof graphResultSchema>;
  };
  graph_undo: {
    request: z.infer<typeof projectIdRequestSchema>;
    response: z.infer<typeof graphResultSchema>;
  };
  graph_redo: {
    request: z.infer<typeof projectIdRequestSchema>;
    response: z.infer<typeof graphResultSchema>;
  };
  source_create_note: {
    request: z.infer<typeof sourceCreateNoteRequestSchema>;
    response: IngestionResult;
  };
  source_import: {
    request: z.infer<typeof sourceImportRequestSchema>;
    response: IngestionResult[];
  };
  source_import_bytes: {
    request: z.infer<typeof sourceImportBytesRequestSchema>;
    response: IngestionResult;
  };
  source_pick_and_import: {
    request: z.infer<typeof sourcePickAndImportRequestSchema>;
    response: IngestionResult[];
  };
  capture_screenshot: {
    request: z.infer<typeof captureScreenshotRequestSchema>;
    response: z.infer<typeof captureScreenshotResultSchema>;
  };
  clipboard_read_input: {
    request: z.infer<typeof clipboardReadInputRequestSchema>;
    response: z.infer<typeof clipboardInputResultSchema>;
  };
  source_list: { request: z.infer<typeof projectIdRequestSchema>; response: Source[] };
  source_preview: {
    request: z.infer<typeof sourcePreviewRequestSchema>;
    response: z.infer<typeof sourcePreviewResultSchema>;
  };
  source_delete: {
    request: z.infer<typeof sourceIdRequestSchema>;
    response: z.infer<typeof deletedResultSchema>;
  };
  ai_credentials_status: {
    request: Record<string, never>;
    response: z.infer<typeof credentialsStatusSchema>;
  };
  ai_set_credential: {
    request: z.infer<typeof aiSetCredentialRequestSchema>;
    response: z.infer<typeof credentialSetResultSchema>;
  };
  ai_clear_credential: {
    request: z.infer<typeof aiClearCredentialRequestSchema>;
    response: z.infer<typeof credentialClearedResultSchema>;
  };
  ai_test_connection: {
    request: Record<string, never>;
    response: z.infer<typeof connectionTestResultSchema>;
  };
  ai_test_nim_connection: {
    request: Record<string, never>;
    response: z.infer<typeof connectionTestResultSchema>;
  };
  ai_test_gemini_connection: {
    request: Record<string, never>;
    response: z.infer<typeof connectionTestResultSchema>;
  };
  ai_get_settings: {
    request: Record<string, never>;
    response: z.infer<typeof aiSettingsSchema>;
  };
  ai_set_settings: {
    request: z.infer<typeof aiSetSettingsRequestSchema>;
    response: z.infer<typeof aiSettingsSchema>;
  };
  ai_analyze: {
    request: z.infer<typeof analyzeCommandRequestSchema>;
    response: AnalyzeResult;
  };
  ai_generate: {
    request: z.infer<typeof aiGenerateRequestSchema>;
    response: z.infer<typeof aiProposalOutcomeSchema>;
  };
  ai_assist: {
    request: z.infer<typeof aiAssistRequestSchema>;
    response: z.infer<typeof aiAssistResultSchema>;
  };
  ai_apply_proposal: {
    request: z.infer<typeof aiApplyProposalRequestSchema>;
    response: z.infer<typeof graphResultSchema>;
  };
  ai_discard_proposal: {
    request: z.infer<typeof aiDiscardProposalRequestSchema>;
    response: z.infer<typeof discardedResultSchema>;
  };
  export_save_image: {
    request: z.infer<typeof exportSaveImageRequestSchema>;
    response: z.infer<typeof exportSaveImageResultSchema>;
  };
  export_project: { request: ExportRequest; response: ExportResult };
}

/** tsc fails if `TAURI_COMMANDS` and `CommandMap` drift apart. */
export const commandNamesMatchMap: [
  Exclude<keyof CommandMap, TauriCommandName> extends never ? true : false,
  Exclude<TauriCommandName, keyof CommandMap> extends never ? true : false,
] = [true, true];
