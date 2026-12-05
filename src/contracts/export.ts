import { z } from "zod";

/**
 * Export service contract. v1 writes a canonical JSON graph or a Markdown outline.
 * This file is types only. The export agent implements `ExportService`.
 */

export const EXPORT_FORMATS = ["json", "markdown"] as const;
export const exportFormatSchema = z.enum(EXPORT_FORMATS);
export type ExportFormat = z.infer<typeof exportFormatSchema>;

export const exportRequestSchema = z
  .object({
    projectId: z.string().uuid(),
    format: exportFormatSchema,
    destinationPath: z.string().min(1).max(4_096),
  })
  .strict();

export type ExportRequest = z.infer<typeof exportRequestSchema>;

export const exportResultSchema = z
  .object({
    format: exportFormatSchema,
    path: z.string().min(1).max(4_096),
    bytesWritten: z.number().int().nonnegative(),
    nodeCount: z.number().int().nonnegative(),
    edgeCount: z.number().int().nonnegative(),
  })
  .strict();

export type ExportResult = z.infer<typeof exportResultSchema>;

export interface ExportService {
  exportProject(request: ExportRequest): Promise<ExportResult>;
}
