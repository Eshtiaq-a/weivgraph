import type { LayoutDirection } from "@/contracts";
import type { ViewMode } from "@/domain";

/** ELK algorithm ids. Kept here so the view never picks a layout ad hoc. */
export const LAYOUT_ALGORITHMS = ["radial", "mrtree", "layered", "rectpacking"] as const;
export type LayoutAlgorithm = (typeof LAYOUT_ALGORITHMS)[number];

/** Which domain edges are layout edges. The graph itself is not filtered. */
export type LayoutEdgePolicy = "hierarchy" | "all" | "none";

export interface LayoutChoice {
  algorithm: LayoutAlgorithm;
  direction: LayoutDirection;
  edges: LayoutEdgePolicy;
}

/**
 * Mind map and tree follow `parent_of`. The knowledge graph uses every relation.
 * Concept cards pack nodes and keep edges as card metadata, not connectors.
 */
const CHOICES: Record<ViewMode, LayoutChoice> = {
  mind_map: { algorithm: "radial", direction: "RADIAL", edges: "hierarchy" },
  tree: { algorithm: "mrtree", direction: "DOWN", edges: "hierarchy" },
  knowledge_graph: { algorithm: "layered", direction: "RIGHT", edges: "all" },
  concept_cards: { algorithm: "rectpacking", direction: "DOWN", edges: "none" },
};

export function layoutChoiceForMode(mode: ViewMode): LayoutChoice {
  const choice = CHOICES[mode];
  return { ...choice };
}
