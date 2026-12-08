import { z } from "zod";
import {
  detailLevelSchema,
  visualizationPreferenceSchema,
} from "@/types/workspace";

/** Typed request prepared for a future AI pipeline (PROMPT 06). No network call yet. */
export const generationRequestSchema = z.object({
  workspaceTitle: z.string().min(1),
  textContent: z.string(),
  visualizationPreference: visualizationPreferenceSchema,
  detailLevel: detailLevelSchema,
  files: z.array(
    z.object({
      id: z.string(),
      name: z.string(),
      kind: z.enum(["image", "document"]),
      mimeType: z.string(),
      sizeBytes: z.number().nonnegative(),
    }),
  ),
  metadata: z.object({
    createdAt: z.string().datetime(),
    sourceCount: z.number().int().nonnegative(),
    hasText: z.boolean(),
    hasImages: z.boolean(),
    hasDocuments: z.boolean(),
  }),
});

export type GenerationRequest = z.infer<typeof generationRequestSchema>;
