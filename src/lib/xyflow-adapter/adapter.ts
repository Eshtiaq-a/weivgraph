import type {
  EditorSelection,
  GraphViewModel,
  LayoutResult,
  ViewAdapter,
  ViewModeSwitch,
} from "@/contracts";
import {
  HIERARCHY_RELATION,
  type KnowledgeGraph,
  type RelationEdge,
  type RelationKind,
  type ViewMode,
} from "@/domain";
import { layoutChoiceForMode, nodeSizeForMode } from "@/lib/layout";
import type { GraphFlowEdge, GraphFlowNode } from "./types";

const RELATION_PHRASE: Record<RelationKind, string> = {
  related_to: "Related to",
  parent_of: "Parent of",
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  derived_from: "Derived from",
};

const RELATION_SHORT: Record<RelationKind, string> = {
  related_to: "related",
  parent_of: "parent",
  supports: "supports",
  contradicts: "contradicts",
  example_of: "example",
  derived_from: "derived",
};

const FALLBACK_GAP = 28;

/**
 * Maps a `GraphViewModel` onto XYFlow nodes and edges.
 * Reads the graph. Does not add, remove, or rewrite domain records.
 */
export const xyflowAdapter: ViewAdapter<GraphFlowNode, GraphFlowEdge> = {
  toView(model) {
    const choice = layoutChoiceForMode(model.mode);
    const size = nodeSizeForMode(model.mode);
    const stored = new Map(
      model.graph.layouts
        .filter((layout) => layout.viewMode === model.mode)
        .map((layout) => [layout.nodeId, layout]),
    );
    const labels = new Map(model.graph.nodes.map((node) => [node.id, node.label]));
    const showLinks = choice.edges === "none";

    const nodes: GraphFlowNode[] = model.graph.nodes.map((node, index) => {
      const layout = stored.get(node.id);
      const width = layout?.width ?? size.width;
      const height = layout?.height ?? size.height;
      return {
        id: node.id,
        type: model.mode === "concept_cards" ? "card" : "concept",
        position: layout
          ? { x: layout.x, y: layout.y }
          : { x: 0, y: index * (size.height + FALLBACK_GAP) },
        width,
        height,
        style: { width, height },
        draggable: false,
        connectable: false,
        deletable: false,
        selectable: true,
        data: {
          label: node.label,
          summary: node.summary,
          kind: node.kind,
          flow:
            model.mode === "mind_map"
              ? "around"
              : choice.direction === "RIGHT"
                ? "horizontal"
                : "vertical",
          links: showLinks ? linksForNode(node.id, model.graph, labels) : [],
        },
      };
    });

    const edges: GraphFlowEdge[] = visibleEdges(model.graph, model.mode).map((edge) => ({
      id: edge.id,
      source: edge.sourceNodeId,
      target: edge.targetNodeId,
      type: model.mode === "tree" ? "smoothstep" : "default",
      label: edge.label ?? RELATION_SHORT[edge.relation],
      deletable: false,
      reconnectable: false,
      data: {
        relation: edge.relation,
        label: edge.label,
      },
    }));

    return { nodes, edges };
  },

  toSelection(selectedNodeIds, selectedEdgeIds) {
    return {
      nodeIds: [...selectedNodeIds],
      edgeIds: [...selectedEdgeIds],
    };
  },
};

type Side = "top" | "right" | "bottom" | "left";

/**
 * Radial positions are not a single ELK direction, so each edge leaves the side
 * that faces the other node. Call this after positions exist.
 */
export function orientConnectorSides(
  nodes: GraphFlowNode[],
  edges: GraphFlowEdge[],
): GraphFlowEdge[] {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  return edges.map((edge) => {
    const source = byId.get(edge.source);
    const target = byId.get(edge.target);
    if (!source || !target) {
      return edge;
    }
    const from = sideToward(
      target.position.x - source.position.x,
      target.position.y - source.position.y,
    );
    return {
      ...edge,
      sourceHandle: `source-${from}`,
      targetHandle: `target-${opposite(from)}`,
    };
  });
}

function sideToward(dx: number, dy: number): Side {
  if (Math.abs(dx) >= Math.abs(dy)) {
    return dx >= 0 ? "right" : "left";
  }
  return dy >= 0 ? "bottom" : "top";
}

function opposite(side: Side): Side {
  switch (side) {
    case "top":
      return "bottom";
    case "bottom":
      return "top";
    case "left":
      return "right";
    case "right":
      return "left";
  }
}

/** Copies layout coordinates onto view nodes. The graph is not an argument. */
export function applyLayoutPositions(
  nodes: GraphFlowNode[],
  result: LayoutResult,
): GraphFlowNode[] {
  const byId = new Map(result.positions.map((position) => [position.nodeId, position]));
  return nodes.map((node) => {
    const position = byId.get(node.id);
    if (!position) {
      return node;
    }
    const width = position.width ?? node.width;
    const height = position.height ?? node.height;
    return {
      ...node,
      position: { x: position.x, y: position.y },
      width,
      height,
      style: { ...node.style, width, height },
    };
  });
}

/**
 * Mode switch is a new projection over the same graph object.
 * A selected node is kept when it still exists. Edge selection is cleared
 * because the visible edge set depends on the mode.
 */
export function projectModeSwitch(
  graph: KnowledgeGraph,
  change: ViewModeSwitch,
): { model: GraphViewModel; selection: EditorSelection } {
  const selectedNodeId =
    change.projectId === graph.projectId &&
    change.selectedNodeId !== null &&
    graph.nodes.some((node) => node.id === change.selectedNodeId)
      ? change.selectedNodeId
      : null;

  return {
    model: { mode: change.to, graph },
    selection: xyflowAdapter.toSelection(selectedNodeId ? [selectedNodeId] : [], []),
  };
}

function visibleEdges(graph: KnowledgeGraph, mode: ViewMode): RelationEdge[] {
  const choice = layoutChoiceForMode(mode);
  if (choice.edges === "none") {
    return [];
  }
  if (choice.edges === "hierarchy") {
    return graph.edges.filter((edge) => edge.relation === HIERARCHY_RELATION);
  }
  return graph.edges;
}

function linksForNode(
  nodeId: string,
  graph: KnowledgeGraph,
  labels: Map<string, string>,
): { id: string; text: string }[] {
  const links: { id: string; text: string }[] = [];
  for (const edge of graph.edges) {
    if (edge.sourceNodeId !== nodeId && edge.targetNodeId !== nodeId) {
      continue;
    }
    const outgoing = edge.sourceNodeId === nodeId;
    const otherId = outgoing ? edge.targetNodeId : edge.sourceNodeId;
    const other = labels.get(otherId) ?? "Unknown";
    const text =
      !outgoing && edge.relation === HIERARCHY_RELATION
        ? `Child of ${other}`
        : outgoing
          ? `${RELATION_PHRASE[edge.relation]} ${other}`
          : `${other} · ${RELATION_SHORT[edge.relation]}`;
    links.push({ id: edge.id, text });
  }
  return links;
}
