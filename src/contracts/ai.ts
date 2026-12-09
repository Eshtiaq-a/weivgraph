import { z } from "zod";
import { LIMITS } from "@/domain/limits";
import { nodeKindSchema, propsSchema, relationKindSchema } from "@/domain/graph";

/**
 * NIM and Gemini request and response contract.
 * The model returns `AiGraphResponse` only. The host wraps a validated proposal
 * in `AnalyzeResult`. There is no OpenAI client.
 */

export const AI_PROVIDERS = ["nim", "gemini"] as const;
export const aiProviderSchema = z.enum(AI_PROVIDERS);
export type AiProviderId = z.infer<typeof aiProviderSchema>;

/** Primary provider. Gemini is the backup. */
export const AI_PROVIDER = "nim" as const;

/** Change these only together with the matching Rust constants. */
export const DEFAULT_NIM_BASE_URL = "https://integrate.api.nvidia.com/v1";
export const DEFAULT_NIM_TEXT_MODEL = "nvidia/nemotron-3-super-120b-a12b";
export const DEFAULT_NIM_VISION_MODEL = "nvidia/nemotron-3.5-super-vl-120b-a12b";
export const DEFAULT_GEMINI_MODEL = "gemini-2.5-flash";
export const DEFAULT_GEMINI_VISION_MODEL = "gemini-2.5-flash";

export type ModelPreset = {
  id: string;
  label: string;
  badge: string;
  description: string;
};

export const NIM_TEXT_MODELS: readonly ModelPreset[] = [
  {
    id: "meta/llama-3.3-70b-instruct",
    label: "Llama 3.3 70B Instruct",
    badge: "Recommended · Fast & Reliable",
    description: "Best everyday balance of speed, clean JSON, and accurate concept extraction.",
  },
  {
    id: "nvidia/llama-3.1-nemotron-70b-instruct",
    label: "Nemotron 70B Instruct",
    badge: "Balanced",
    description: "NVIDIA-tuned 70B model with strong hierarchical reasoning.",
  },
  {
    id: "meta/llama-3.1-8b-instruct",
    label: "Llama 3.1 8B Instruct",
    badge: "Ultra Fast",
    description: "Lowest latency for quick notes and rapid graph iteration.",
  },
  {
    id: "nvidia/nemotron-3-super-120b-a12b",
    label: "Nemotron 3 Super 120B",
    badge: "Deep Reasoning",
    description: "Large 120B model for dense synthesis (slower response time).",
  },
  {
    id: "qwen/qwen2.5-72b-instruct",
    label: "Qwen 2.5 72B Instruct",
    badge: "Academic & Multilingual",
    description: "Strong on academic PDFs, technical concepts, and non-English notes.",
  },
  {
    id: "mistralai/mistral-large-2-instruct",
    label: "Mistral Large 2",
    badge: "Structured JSON",
    description: "High schema adherence for complex outlines and multi-source graphs.",
  },
];

export const NIM_VISION_MODELS: readonly ModelPreset[] = [
  {
    id: "meta/llama-3.2-90b-vision-instruct",
    label: "Llama 3.2 90B Vision",
    badge: "Recommended · High Accuracy",
    description: "Best for lecture slides, architecture diagrams, and dense screenshots.",
  },
  {
    id: "meta/llama-3.2-11b-vision-instruct",
    label: "Llama 3.2 11B Vision",
    badge: "Fast Vision",
    description: "Quick screenshot & slide extraction with much lower latency.",
  },
  {
    id: "nvidia/nemotron-3.5-super-vl-120b-a12b",
    label: "Nemotron 3.5 Super VL 120B",
    badge: "Deep Vision",
    description: "Large 120B multimodal model for detailed visual analysis (slower).",
  },
  {
    id: "microsoft/phi-3.5-vision-instruct",
    label: "Phi-3.5 Vision",
    badge: "Lightweight",
    description: "Compact, fast vision model for clean text slides.",
  },
];

export const GEMINI_TEXT_MODELS: readonly ModelPreset[] = [
  {
    id: "gemini-2.5-flash",
    label: "Gemini 2.5 Flash",
    badge: "Recommended · Fast & Smart",
    description: "Best all-around speed, free-tier quota, and structured graph quality.",
  },
  {
    id: "gemini-2.5-pro",
    label: "Gemini 2.5 Pro",
    badge: "Deep Reasoning",
    description: "Highest accuracy for complex academic PDFs & multi-source synthesis.",
  },
  {
    id: "gemini-2.0-flash",
    label: "Gemini 2.0 Flash",
    badge: "Ultra Fast",
    description: "Very fast generation with reliable JSON output.",
  },
  {
    id: "gemini-2.0-flash-lite",
    label: "Gemini 2.0 Flash-Lite",
    badge: "Lightweight",
    description: "Fastest & lowest cost for quick notes and simple outlines.",
  },
];

export const GEMINI_VISION_MODELS: readonly ModelPreset[] = [
  {
    id: "gemini-2.5-flash",
    label: "Gemini 2.5 Flash",
    badge: "Recommended · Fast Vision",
    description: "Excellent OCR, diagram understanding, and slide-to-graph extraction.",
  },
  {
    id: "gemini-2.5-pro",
    label: "Gemini 2.5 Pro",
    badge: "Deep Vision",
    description: "Best for dense charts, equations, and multi-panel diagrams.",
  },
  {
    id: "gemini-2.0-flash",
    label: "Gemini 2.0 Flash",
    badge: "Fast Multimodal",
    description: "Quick screenshot analysis with strong free-tier limits.",
  },
];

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
    provider: aiProviderSchema,
    model: z
      .string()
      .min(1)
      .max(200)
      .refine((id) => !id.startsWith("gpt-") && !id.startsWith("openai/"), {
        message: "OpenAI models are not used",
      }),
    proposal: aiGraphResponseSchema,
    warnings: z
      .array(z.string().max(LIMITS.warningMax))
      .max(LIMITS.maxWarnings)
      .default([]),
  })
  .strict();

export type AnalyzeResult = z.infer<typeof analyzeResultSchema>;
