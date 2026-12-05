import { z } from "zod";

export const visualizationPreferenceSchema = z.enum([
  "automatic",
  "mind_map",
  "tree",
  "knowledge_graph",
  "concept_cards",
]);

export type VisualizationPreference = z.infer<typeof visualizationPreferenceSchema>;

export const detailLevelSchema = z.enum(["simple", "balanced", "detailed"]);
export type DetailLevel = z.infer<typeof detailLevelSchema>;

export const sourceKindSchema = z.enum(["note", "image", "document"]);
export type SourceKind = z.infer<typeof sourceKindSchema>;

export const workspaceSourceSchema = z.object({
  id: z.string().uuid(),
  kind: sourceKindSchema,
  name: z.string(),
  mimeType: z.string().optional(),
  sizeBytes: z.number().nonnegative().optional(),
  /** Object URL or data URL for image preview only (ephemeral for blobs). */
  previewUrl: z.string().optional(),
});

export type WorkspaceSource = z.infer<typeof workspaceSourceSchema>;

export const workspaceSchema = z.object({
  id: z.string().uuid(),
  title: z.string().min(1),
  description: z.string().default(""),
  favorite: z.boolean().default(false),
  visualizationPreference: visualizationPreferenceSchema.default("automatic"),
  detailLevel: detailLevelSchema.default("balanced"),
  sourceCount: z.number().int().nonnegative().default(0),
  createdAt: z.string().datetime(),
  updatedAt: z.string().datetime(),
});

export type Workspace = z.infer<typeof workspaceSchema>;

export const VISUALIZATION_OPTIONS: Array<{
  value: VisualizationPreference;
  label: string;
  description: string;
}> = [
  {
    value: "automatic",
    label: "Automatic",
    description: "Let WeivGraph choose the best structure for your content.",
  },
  {
    value: "mind_map",
    label: "Mind Map",
    description: "Central topic with branching ideas — great for brainstorming.",
  },
  {
    value: "tree",
    label: "Hierarchical Tree",
    description: "Clear parent–child levels for outlines and taxonomies.",
  },
  {
    value: "knowledge_graph",
    label: "Knowledge Graph",
    description: "Many-to-many relationships across connected concepts.",
  },
  {
    value: "concept_cards",
    label: "Concept Cards",
    description: "Readable cards focused on concepts and facts.",
  },
];

export const DETAIL_LEVEL_OPTIONS: Array<{
  value: DetailLevel;
  label: string;
  description: string;
}> = [
  {
    value: "simple",
    label: "Simple",
    description: "Main concepts only — easy to scan.",
  },
  {
    value: "balanced",
    label: "Balanced",
    description: "Main and supporting concepts with useful explanations.",
  },
  {
    value: "detailed",
    label: "Detailed",
    description: "Subtopics, relationships, and richer context.",
  },
];
