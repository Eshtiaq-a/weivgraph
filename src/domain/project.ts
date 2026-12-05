import { z } from "zod";
import { knowledgeGraphSchema, viewModeSchema } from "@/domain/graph";
import { GRAPH_SCHEMA_VERSION, LIMITS } from "@/domain/limits";
import { isoDateTimeSchema } from "@/domain/time";

/**
 * Project and source contracts. Sources are first-class records; the graph is
 * edited independently after extraction. This module does not touch the filesystem.
 */

export const SOURCE_KINDS = ["note", "image", "pdf", "docx", "transcript"] as const;
export const sourceKindSchema = z.enum(SOURCE_KINDS);
export type SourceKind = z.infer<typeof sourceKindSchema>;

/** Accepted by the schema so later work does not invent a new kind. Not implemented. */
export const RESERVED_SOURCE_KINDS = [
  "transcript",
] as const satisfies readonly SourceKind[];

export const EXTRACT_STATUSES = ["pending", "ready", "failed"] as const;
export const extractStatusSchema = z.enum(EXTRACT_STATUSES);
export type ExtractStatus = z.infer<typeof extractStatusSchema>;

export const EXTRACT_BLOCK_KINDS = ["paragraph", "heading", "page"] as const;
export const extractBlockSchema = z
  .object({
    kind: z.enum(EXTRACT_BLOCK_KINDS),
    text: z.string().max(LIMITS.maxExtractCharsPerSource),
    page: z.number().int().positive().nullable().default(null),
  })
  .strict();

export type ExtractBlock = z.infer<typeof extractBlockSchema>;

export const projectSchema = z
  .object({
    id: z.string().uuid(),
    name: z.string().trim().min(1).max(LIMITS.projectNameMax),
    createdAt: isoDateTimeSchema,
    updatedAt: isoDateTimeSchema,
    schemaVersion: z.literal(GRAPH_SCHEMA_VERSION),
    defaultView: viewModeSchema,
    revision: z.number().int().nonnegative(),
  })
  .strict();

export type Project = z.infer<typeof projectSchema>;

export const projectSummarySchema = z
  .object({
    id: z.string().uuid(),
    name: z.string().min(1).max(LIMITS.projectNameMax),
    updatedAt: isoDateTimeSchema,
    defaultView: viewModeSchema,
    nodeCount: z.number().int().nonnegative(),
    edgeCount: z.number().int().nonnegative(),
  })
  .strict();

export type ProjectSummary = z.infer<typeof projectSummarySchema>;

export const sourceSchema = z
  .object({
    id: z.string().uuid(),
    projectId: z.string().uuid(),
    kind: sourceKindSchema,
    title: z.string().trim().min(1).max(LIMITS.noteTitleMax),
    createdAt: isoDateTimeSchema,
    updatedAt: isoDateTimeSchema,
    rawUri: z.string().min(1).max(4096).nullable().default(null),
    checksum: z.string().min(1).max(128).nullable().default(null),
    extractStatus: extractStatusSchema,
    extractError: z.string().min(1).max(2_000).nullable().default(null),
  })
  .strict();

export type Source = z.infer<typeof sourceSchema>;

export const extractedContentSchema = z
  .object({
    id: z.string().uuid(),
    sourceId: z.string().uuid(),
    text: z.string().max(LIMITS.maxExtractCharsPerSource),
    blocks: z.array(extractBlockSchema).max(LIMITS.maxExtractBlocks).default([]),
    extractedAt: isoDateTimeSchema,
  })
  .strict();

export type ExtractedContent = z.infer<typeof extractedContentSchema>;

export const projectSnapshotSchema = z
  .object({
    project: projectSchema,
    sources: z.array(sourceSchema).max(LIMITS.maxSourcesPerAnalyze * 20),
    graph: knowledgeGraphSchema,
  })
  .strict()
  .superRefine((snapshot, ctx) => {
    if (snapshot.graph.projectId !== snapshot.project.id) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Graph projectId does not match the project",
        path: ["graph", "projectId"],
      });
    }
    if (snapshot.graph.revision !== snapshot.project.revision) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Graph revision does not match the project",
        path: ["graph", "revision"],
      });
    }
    snapshot.sources.forEach((source, index) => {
      if (source.projectId !== snapshot.project.id) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Source projectId does not match the project",
          path: ["sources", index, "projectId"],
        });
      }
    });
  });

export type ProjectSnapshot = z.infer<typeof projectSnapshotSchema>;
