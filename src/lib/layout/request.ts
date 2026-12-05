import type { LayoutRequest } from "@/contracts";
import { HIERARCHY_RELATION, type KnowledgeGraph, type ViewMode } from "@/domain";
import { layoutChoiceForMode } from "./choice";
import { nodeSizeForMode } from "./metrics";

/**
 * Builds an ELK request from the domain graph. Does not copy or change the graph.
 * `source` and `target` exist only on this request.
 */
export function buildLayoutRequest(graph: KnowledgeGraph, mode: ViewMode): LayoutRequest {
  const choice = layoutChoiceForMode(mode);
  const size = nodeSizeForMode(mode);

  return {
    mode,
    direction: choice.direction,
    nodes: graph.nodes.map((node) => ({
      id: node.id,
      width: size.width,
      height: size.height,
    })),
    edges: graph.edges
      .filter((edge) => {
        if (choice.edges === "all") {
          return true;
        }
        if (choice.edges === "hierarchy") {
          return edge.relation === HIERARCHY_RELATION;
        }
        return false;
      })
      .map((edge) => ({
        id: edge.id,
        source: edge.sourceNodeId,
        target: edge.targetNodeId,
      })),
  };
}

/** True when every node already has a stored position for this mode. */
export function hasCompleteLayout(graph: KnowledgeGraph, mode: ViewMode): boolean {
  const placed = new Set(
    graph.layouts
      .filter((layout) => layout.viewMode === mode)
      .map((layout) => layout.nodeId),
  );
  return graph.nodes.every((node) => placed.has(node.id));
}
