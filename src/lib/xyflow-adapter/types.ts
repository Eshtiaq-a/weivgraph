import type { Edge, Node } from "@xyflow/react";
import type { NodeKind, RelationKind } from "@/domain";

export type FlowLink = {
  id: string;
  text: string;
};

export type FlowNodeData = {
  label: string;
  summary: string | null;
  kind: NodeKind;
  links: FlowLink[];
  /** Handle placement. Cards ignore it. Mind map uses a handle on every side. */
  flow: "vertical" | "horizontal" | "around";
};

export type GraphFlowNode = Node<FlowNodeData, "concept" | "card">;

export type FlowEdgeData = {
  relation: RelationKind;
  label: string | null;
};

export type GraphFlowEdge = Edge<FlowEdgeData, "default" | "smoothstep">;
