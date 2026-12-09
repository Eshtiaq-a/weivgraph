import { z } from "zod";
import { LIMITS } from "@/domain/limits";
import { aiGraphResponseSchema } from "@/contracts/ai";
import { ingestionResultSchema } from "@/contracts/ingestion";

export const ENGINE_MODES = ["local", "cloud"] as const;
export const engineModeSchema = z.enum(ENGINE_MODES);
export type EngineMode = z.infer<typeof engineModeSchema>;

export const RESULT_PROVIDERS = ["local", "nim", "gemini"] as const;
export const resultProviderSchema = z.enum(RESULT_PROVIDERS);
export type ResultProviderId = z.infer<typeof resultProviderSchema>;

/**
 * Contracts for the native input surfaces (screenshot, paste, file picker) and
 * for the AI generate / assist commands. Rust mirrors these in
 * `src-tauri/src/commands/{capture,assist}.rs`. Change both sides together.
 */

// ---------------------------------------------------------------- input

export const CAPTURE_MODES = ["region", "window", "screen"] as const;
export const captureModeSchema = z.enum(CAPTURE_MODES);
export type CaptureMode = z.infer<typeof captureModeSchema>;

export const captureScreenshotRequestSchema = z
  .object({ projectId: z.string().uuid(), mode: captureModeSchema })
  .strict();

/** `cancelled` is true when the user pressed Escape in the macOS capture UI. */
export const captureScreenshotResultSchema = z
  .object({
    cancelled: z.boolean(),
    result: ingestionResultSchema.nullable(),
  })
  .strict();
export type CaptureScreenshotResult = z.infer<typeof captureScreenshotResultSchema>;

export const clipboardReadInputRequestSchema = z
  .object({ projectId: z.string().uuid() })
  .strict();

export const clipboardInputResultSchema = z
  .object({
    kind: z.enum(["image", "text", "empty"]),
    result: ingestionResultSchema.nullable(),
    text: z.string().nullable(),
  })
  .strict();
export type ClipboardInputResult = z.infer<typeof clipboardInputResultSchema>;

export const IMPORTABLE_EXTENSIONS = ["txt", "md", "markdown", "pdf", "png", "jpg", "jpeg", "webp"] as const;

/** Clipboard or in-memory file bytes (base64, no data: prefix). */
export const sourceImportBytesRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    fileName: z.string().trim().min(1).max(255),
    dataBase64: z.string().min(1).max(Math.ceil((LIMITS.maxImportFileBytes * 4) / 3) + 4),
  })
  .strict();

export const sourcePickAndImportRequestSchema = z
  .object({ projectId: z.string().uuid() })
  .strict();

export const sourcePreviewRequestSchema = z.object({ sourceId: z.string().uuid() }).strict();

/** Image sources return a data URL thumbnail; text sources return the first characters. */
export const sourcePreviewResultSchema = z
  .object({
    sourceId: z.string().uuid(),
    imageDataUrl: z.string().nullable(),
    text: z.string().nullable(),
    pageCount: z.number().int().nonnegative().nullable(),
  })
  .strict();
export type SourcePreview = z.infer<typeof sourcePreviewResultSchema>;

export const exportSaveImageRequestSchema = z
  .object({
    suggestedName: z.string().trim().min(1).max(255),
    format: z.enum(["png", "svg"]),
    dataBase64: z.string().min(1),
  })
  .strict();

export const exportSaveImageResultSchema = z
  .object({ saved: z.boolean(), path: z.string().nullable() })
  .strict();

// ---------------------------------------------------------------- AI generate

/**
 * Generate a graph proposal from typed text and/or stored sources.
 * The host chunks long text and PDFs, routes images to the vision model,
 * merges chunk proposals, and tags nodes with `sourceIds`.
 * Nothing is written to the graph: the client reviews and applies the proposal.
 */
export const aiGenerateRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    text: z.string().max(LIMITS.maxExtractCharsPerSource).nullable().default(null),
    sourceIds: z.array(z.string().uuid()).max(LIMITS.maxSourcesPerAnalyze).default([]),
    focus: z.string().max(LIMITS.focusMax).nullable().default(null),
    mode: engineModeSchema.optional(),
  })
  .strict()
  .refine((req) => (req.text?.trim().length ?? 0) > 0 || req.sourceIds.length > 0, {
    message: "Provide text or at least one source",
  });
export type AiGenerateRequest = z.input<typeof aiGenerateRequestSchema>;

export const aiProposalOutcomeSchema = z
  .object({
    proposalId: z.string().uuid(),
    projectId: z.string().uuid(),
    provider: resultProviderSchema,
    model: z.string().min(1),
    proposal: aiGraphResponseSchema,
    warnings: z.array(z.string().max(LIMITS.warningMax)).max(LIMITS.maxWarnings).default([]),
  })
  .strict();
export type AiProposalOutcome = z.infer<typeof aiProposalOutcomeSchema>;

// ---------------------------------------------------------------- AI assist

export const ASSIST_ACTIONS = [
  /** New child concepts under one node (proposal). */
  "expand_node",
  /** Plain-language explanation of one node (text). */
  "explain_node",
  /** Why two nodes are connected (text). */
  "explain_relation",
  /** Missing edges between existing nodes (proposal, edges only). */
  "find_relations",
  /** Merge duplicates and drop noise (proposal may remove ids). */
  "simplify",
  /** Better structure, clearer labels, missing hierarchy (proposal). */
  "improve",
  /** Short summary written into the node summary (text). */
  "summarize_node",
] as const;
export const assistActionSchema = z.enum(ASSIST_ACTIONS);
export type AssistAction = z.infer<typeof assistActionSchema>;

export const TEXT_ASSIST_ACTIONS: readonly AssistAction[] = [
  "explain_node",
  "explain_relation",
  "summarize_node",
];

/** The host loads the current graph from SQLite; the client only names targets. */
export const aiAssistRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    action: assistActionSchema,
    nodeIds: z.array(z.string().uuid()).max(50).default([]),
    edgeIds: z.array(z.string().uuid()).max(50).default([]),
    instruction: z.string().max(LIMITS.focusMax).nullable().default(null),
    mode: engineModeSchema.optional(),
  })
  .strict();
export type AiAssistRequest = z.input<typeof aiAssistRequestSchema>;

export const aiAssistResultSchema = z
  .object({
    action: assistActionSchema,
    provider: resultProviderSchema,
    model: z.string().min(1),
    /** Set for text actions. */
    text: z.string().max(LIMITS.nodeSummaryMax * 4).nullable(),
    /** Set for graph actions. Refs may be existing node UUIDs. */
    proposal: aiProposalOutcomeSchema.nullable(),
  })
  .strict();
export type AiAssistResult = z.infer<typeof aiAssistResultSchema>;

// ---------------------------------------------------------------- menu events

/** Emitted by the native menu as `menu` events with this id as payload. */
export const MENU_ACTIONS = [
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
] as const;
export const menuActionSchema = z.enum(MENU_ACTIONS);
export type MenuAction = z.infer<typeof menuActionSchema>;
