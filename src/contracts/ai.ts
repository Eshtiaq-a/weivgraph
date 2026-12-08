import { z } from "zod";
import { LIMITS } from "@/domain/limits";
import { nodeKindSchema, propsSchema, relationKindSchema } from "@/domain/graph";

/**
 * Gemini request and response contract.
 * The model returns `AiGraphResponse` only. The host wraps a validated proposal
 * in `AnalyzeResult`. No OpenAI shapes belong here.
 */

export const AI_PROVIDER = "gemini" as const;

/** Change the model only here and in the matching Rust constant, together. */
export const DEFAULT_GEMINI_MODEL = "gemini-2.5-flash";

/** NIM text and vision models. Gemini multimodal is the image backup. */
export const DEFAULT_TEXT_MODEL = "nvidia/nemotron-3-super-120b-a12b";
export const DEFAULT_VISION_MODEL = "nvidia/nemotron-3.5-super-vl-120b-a12b";

export const ANALYZE_MODELS = [
  DEFAULT_TEXT_MODEL,
  DEFAULT_VISION_MODEL,
  DEFAULT_GEMINI_MODEL,
] as const;

export const tempIdSchema = z.string().regex(/^tmp_[A-Za-z0-9_-]{1,64}$/);
export const entityRefSchema = z.union([tempIdSchema, z.string().uuid()]);

export const aiProposalNodeSchema = z
  .object({
    tempId: tempIdSchema,
    label: z.string().trim().min(1).max(LIMITS.nodeLabelMax),
    summary: z.string().max(LIMITS.nodeSummaryMax).nullable().default(null),
    kind: nodeKindSchema,
    props: propsSchema,
    sourceIds: z.array(z.string().uuid()).max(LIMITS.sourceIdsPerEntity).default([]),
  })
  .strict();

export type AiProposalNode = z.infer<typeof aiProposalNodeSchema>;

export const aiProposalEdgeSchema = z
  .object({
    tempId: tempIdSchema,
    /** `tmp_*` for a node in this proposal, or a UUID of a node already stored. */
    sourceRef: entityRefSchema,
    targetRef: entityRefSchema,
    relation: relationKindSchema,
    label: z.string().max(LIMITS.edgeLabelMax).nullable().default(null),
    weight: z.number().finite().min(0).max(1).nullable().default(null),
    props: propsSchema,
  })
  .strict();

export type AiProposalEdge = z.infer<typeof aiProposalEdgeSchema>;

export const aiGraphResponseSchema = z
  .object({
    nodes: z.array(aiProposalNodeSchema).max(LIMITS.maxProposalNodes),
    edges: z.array(aiProposalEdgeSchema).max(LIMITS.maxProposalEdges),
    removedNodeIds: z.array(z.string().uuid()).max(LIMITS.maxProposalNodes).default([]),
    removedEdgeIds: z.array(z.string().uuid()).max(LIMITS.maxProposalEdges).default([]),
    notes: z.string().max(LIMITS.aiNotesMax).nullable().default(null),
  })
  .strict()
  .superRefine((proposal, ctx) => {
    const nodeTempIds = new Set<string>();
    for (const node of proposal.nodes) {
      if (nodeTempIds.has(node.tempId)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: `Duplicate node tempId ${node.tempId}`,
          path: ["nodes"],
        });
      }
      nodeTempIds.add(node.tempId);
    }

    const edgeTempIds = new Set<string>();
    const identity = new Set<string>();
    for (const edge of proposal.edges) {
      if (edgeTempIds.has(edge.tempId) || nodeTempIds.has(edge.tempId)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: `Duplicate tempId ${edge.tempId}`,
          path: ["edges"],
        });
      }
      edgeTempIds.add(edge.tempId);
      if (edge.sourceRef === edge.targetRef) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Proposal edges cannot connect a node to itself",
          path: ["edges"],
        });
      }
      for (const ref of [edge.sourceRef, edge.targetRef]) {
        if (ref.startsWith("tmp_") && !nodeTempIds.has(ref)) {
          ctx.addIssue({
            code: z.ZodIssueCode.custom,
            message: `Unknown temp id ${ref}`,
            path: ["edges"],
          });
        }
      }
      const key = `${edge.sourceRef}\0${edge.targetRef}\0${edge.relation}`;
      if (identity.has(key)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Duplicate proposal edge",
          path: ["edges"],
        });
      }
      identity.add(key);
    }
  });

export type AiGraphResponse = z.infer<typeof aiGraphResponseSchema>;

export function parseAiGraphResponse(input: unknown): AiGraphResponse {
  return aiGraphResponseSchema.parse(input);
}

/**
 * Drop one surrounding markdown fence. The schema still rejects non-JSON.
 * A fence with a language tag other than `json` is left unchanged.
 */
export function stripMarkdownFence(text: string): string {
  const trimmed = text.trim();
  if (!trimmed.startsWith("```")) {
    return trimmed;
  }
  const withoutOpen = trimmed.slice(3);
  const newline = withoutOpen.indexOf("\n");
  if (newline === -1) {
    return trimmed;
  }
  const language = withoutOpen.slice(0, newline).trim().toLowerCase();
  if (language !== "" && language !== "json") {
    return trimmed;
  }
  let body = withoutOpen.slice(newline + 1);
  if (body.endsWith("```")) {
    body = body.slice(0, -3);
  }
  return body.trim();
}

/** Zod boundary for model text. Strips one fence, then rejects invalid JSON. */
export function parseModelGraphText(text: string): AiGraphResponse {
  const stripped = stripMarkdownFence(text);
  try {
    return parseAiGraphResponse(JSON.parse(stripped) as unknown);
  } catch (error) {
    if (error instanceof SyntaxError) {
      return parseAiGraphResponse(stripped);
    }
    throw error;
  }
}

export const analyzeRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    sourceIds: z.array(z.string().uuid()).min(1).max(LIMITS.maxSourcesPerAnalyze),
    focus: z.string().max(LIMITS.focusMax).nullable().default(null),
    includeExistingGraph: z.boolean().default(true),
  })
  .strict();

export type AnalyzeRequest = z.infer<typeof analyzeRequestSchema>;

export const analyzeResultSchema = z
  .object({
    proposalId: z.string().uuid(),
    projectId: z.string().uuid(),
    model: z.enum(ANALYZE_MODELS),
    proposal: aiGraphResponseSchema,
    warnings: z
      .array(z.string().max(LIMITS.warningMax))
      .max(LIMITS.maxWarnings)
      .default([]),
  })
  .strict();

export type AnalyzeResult = z.infer<typeof analyzeResultSchema>;
