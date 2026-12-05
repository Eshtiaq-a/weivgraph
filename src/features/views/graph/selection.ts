import type { EditorSelection } from "@/contracts";
import type { KnowledgeGraph } from "@/domain";

export const EMPTY_SELECTION: EditorSelection = { nodeIds: [], edgeIds: [] };

export function sameSelection(left: EditorSelection, right: EditorSelection): boolean {
  return sameIds(left.nodeIds, right.nodeIds) && sameIds(left.edgeIds, right.edgeIds);
}

/** Replace the selection, or toggle one node while keeping the other selected ids. */
export function selectNode(
  current: EditorSelection,
  nodeId: string,
  extend: boolean,
): EditorSelection {
  if (!extend) {
    return { nodeIds: [nodeId], edgeIds: [] };
  }
  const nodeIds = current.nodeIds.includes(nodeId)
    ? current.nodeIds.filter((id) => id !== nodeId)
    : [...current.nodeIds, nodeId];
  return { nodeIds, edgeIds: current.edgeIds };
}

/** Replace the selection, or toggle one edge while keeping the other selected ids. */
export function selectEdge(
  current: EditorSelection,
  edgeId: string,
  extend: boolean,
): EditorSelection {
  if (!extend) {
    return { nodeIds: [], edgeIds: [edgeId] };
  }
  const edgeIds = current.edgeIds.includes(edgeId)
    ? current.edgeIds.filter((id) => id !== edgeId)
    : [...current.edgeIds, edgeId];
  return { nodeIds: current.nodeIds, edgeIds };
}

/** Drop ids the graph no longer contains. Mode changes clear edges. */
export function selectionForGraph(
  graph: KnowledgeGraph,
  selection: EditorSelection,
  edges: "keep" | "clear",
): EditorSelection {
  const nodeIds = new Set(graph.nodes.map((node) => node.id));
  const edgeIds = new Set(graph.edges.map((edge) => edge.id));
  return {
    nodeIds: selection.nodeIds.filter((id) => nodeIds.has(id)),
    edgeIds: edges === "clear" ? [] : selection.edgeIds.filter((id) => edgeIds.has(id)),
  };
}

function sameIds(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && left.every((id, index) => id === right[index]);
}
