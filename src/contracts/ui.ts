import type { KnowledgeGraph, LayoutPosition, ViewMode } from "@/domain/graph";

/**
 * UI integration types. These are not persisted and they are not XYFlow types.
 * A view adapter maps `GraphViewModel` to a canvas library at the edge of the feature.
 */

export interface EditorSelection {
  nodeIds: string[];
  edgeIds: string[];
}

export interface ViewModeSwitch {
  projectId: string;
  from: ViewMode;
  to: ViewMode;
  /** Kept when that node exists in the target projection. */
  selectedNodeId: string | null;
}

export const LAYOUT_DIRECTIONS = ["RIGHT", "DOWN", "RADIAL"] as const;
export type LayoutDirection = (typeof LAYOUT_DIRECTIONS)[number];

/** ELK input. `source` and `target` here are layout endpoints, not stored columns. */
export interface LayoutNodeInput {
  id: string;
  width: number;
  height: number;
}

export interface LayoutEdgeInput {
  id: string;
  source: string;
  target: string;
}

export interface LayoutRequest {
  mode: ViewMode;
  nodes: LayoutNodeInput[];
  edges: LayoutEdgeInput[];
  direction: LayoutDirection;
}

export interface LayoutResult {
  mode: ViewMode;
  positions: LayoutPosition[];
}

export interface GraphViewModel {
  mode: ViewMode;
  graph: KnowledgeGraph;
}

/**
 * The view agent implements this twice at most: once for XYFlow canvases and
 * once if a non-canvas surface needs a different node type. `TNode` stays in the view module.
 */
export interface ViewAdapter<TNode, TEdge> {
  toView(model: GraphViewModel): { nodes: TNode[]; edges: TEdge[] };
  toSelection(selectedNodeIds: string[], selectedEdgeIds: string[]): EditorSelection;
}
