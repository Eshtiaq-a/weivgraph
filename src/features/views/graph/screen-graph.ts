import type { ViewMode } from "@/domain";
import { nodeSizeForMode } from "@/lib/layout";
import type { GraphFlowEdge, GraphFlowNode } from "@/lib/xyflow-adapter";
import type { ScreenEdge, ScreenGraph, ScreenNode } from "./image-export";

type Side = NonNullable<ScreenEdge["sourceSide"]>;

/** Reads the nodes and edges React Flow is drawing. Does not relayout the graph. */
export function toScreenGraph(
  mode: ViewMode,
  nodes: readonly GraphFlowNode[],
  edges: readonly GraphFlowEdge[],
): ScreenGraph {
  return {
    mode,
    nodes: nodes.map((node) => toScreenNode(mode, node)),
    edges: edges.map((edge) => toScreenEdge(edge)),
  };
}

function toScreenNode(mode: ViewMode, node: GraphFlowNode): ScreenNode {
  const fallback = nodeSizeForMode(mode);
  return {
    id: node.id,
    x: node.position.x,
    y: node.position.y,
    width: positive(node.width) ?? positive(node.measured?.width) ?? fallback.width,
    height: positive(node.height) ?? positive(node.measured?.height) ?? fallback.height,
    label: node.data.label,
    kind: node.data.kind,
    summary: node.data.summary,
    variant: node.type === "card" ? "card" : "concept",
    selected: node.selected === true,
    links: node.data.links.map((link) => ({ id: link.id, text: link.text })),
    flow: node.data.flow,
  };
}

function toScreenEdge(edge: GraphFlowEdge): ScreenEdge {
  const label = typeof edge.label === "string" ? edge.label : "";
  return {
    id: edge.id,
    source: edge.source,
    target: edge.target,
    label,
    curve: edge.type === "smoothstep" ? "smoothstep" : "bezier",
    selected: edge.selected === true,
    sourceSide: sideFromHandle(edge.sourceHandle),
    targetSide: sideFromHandle(edge.targetHandle),
  };
}

function sideFromHandle(handle: string | null | undefined): Side | undefined {
  const side = handle?.split("-").at(-1);
  if (side === "top" || side === "right" || side === "bottom" || side === "left") {
    return side;
  }
  return undefined;
}

function positive(value: number | undefined): number | undefined {
  return typeof value === "number" && value > 0 ? value : undefined;
}
