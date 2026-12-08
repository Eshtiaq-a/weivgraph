import { z } from "zod";
import {
  RESERVED_SOURCE_KINDS,
  extractedContentSchema,
  sourceSchema,
} from "@/domain/project";
import { appErrorSchema } from "@/contracts/errors";

/**
 * Result of bringing one source into a project.
 * Extractors return text and blocks. They do not call Gemini.
 * Image sources may be `ready` with a null extract: vision runs later in `ai_analyze`.
 */

const reservedKinds: readonly string[] = RESERVED_SOURCE_KINDS;

export const ingestionResultSchema = z
  .object({
    source: sourceSchema,
    extract: extractedContentSchema.nullable(),
    error: appErrorSchema.nullable(),
  })
  .strict()
  .superRefine((result, ctx) => {
    if (result.extract && result.extract.sourceId !== result.source.id) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Extract sourceId does not match the source",
        path: ["extract", "sourceId"],
      });
    }

    if (
      reservedKinds.includes(result.source.kind) &&
      result.source.extractStatus !== "pending"
    ) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Reserved source kinds stay pending until a later phase",
        path: ["source", "extractStatus"],
      });
    }

    if (result.source.extractStatus === "failed" && result.error === null) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "A failed ingestion requires an error",
        path: ["error"],
      });
    }

    if (result.source.extractStatus !== "failed" && result.error !== null) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Only a failed ingestion carries an error",
        path: ["error"],
      });
    }

    const needsText =
      result.source.extractStatus === "ready" &&
      (result.source.kind === "note" ||
        result.source.kind === "pdf" ||
        result.source.kind === "docx");
    if (needsText && result.extract === null) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "A ready text source requires extracted content",
        path: ["extract"],
      });
    }
  });

export type IngestionResult = z.infer<typeof ingestionResultSchema>;
