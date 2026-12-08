import { describe, expect, it } from "vitest";
import { VIEW_MODES, parseKnowledgeGraph } from "@/domain";
import { fixtureGraph } from "@/features/views/graph/fixture";
import {
  applyLayoutPositions,
  orientConnectorSides,
  projectModeSwitch,
  xyflowAdapter,
} from "./adapter";
import type { GraphFlowNode } from "./types";

const PHOTOSYNTHESIS = "22222222-2222-4222-8222-222222222222";
const CHLOROPHYLL = "33333333-3333-4333-8333-333333333333";
const PARENT_EDGE = "44444444-4444-4444-8444-444444444444";

describe("xyflow adapter", () => {
  it("projects the fixture in every mode without mutating it", () => {
    const nodes = fixtureGraph.nodes;
    const edges = fixtureGraph.edges;
    const layouts = fixtureGraph.layouts;
    const before = structuredClone(fixtureGraph);

    for (const mode of VIEW_MODES) {
      const view = xyflowAdapter.toView({ mode, graph: fixtureGraph });
      expect(view.nodes.map((node) => node.id)).toEqual([PHOTOSYNTHESIS, CHLOROPHYLL]);
      expect(view.nodes.map((node) => node.data.label)).toEqual([
        "Photosynthesis",
        "Chlorophyll",
      ]);
      expect(view.nodes.every((node) => node.position)).toBe(true);
      expect("position" in (fixtureGraph.nodes[0] ?? {})).toBe(false);
      if (mode === "concept_cards") {
        expect(view.edges).toEqual([]);
        expect(view.nodes.every((node) => node.type === "card")).toBe(true);
        expect(view.nodes[0]?.data.links.map((link) => link.text)).toEqual([
          "Parent of Chlorophyll",
        ]);
        expect(view.nodes[1]?.data.links.map((link) => link.text)).toEqual([
          "Child of Photosynthesis",
        ]);
      } else if (mode === "knowledge_graph") {
        expect(view.edges.map((edge) => edge.id)).toEqual([PARENT_EDGE]);
        expect(view.edges[0]?.source).toBe(PHOTOSYNTHESIS);
        expect(view.edges[0]?.target).toBe(CHLOROPHYLL);
      } else {
        expect(view.edges.map((edge) => edge.id)).toEqual([PARENT_EDGE]);
      }
    }

    expect(fixtureGraph).toEqual(before);
    expect(fixtureGraph.nodes).toBe(nodes);
    expect(fixtureGraph.edges).toBe(edges);
    expect(fixtureGraph.layouts).toBe(layouts);
  });

  it("hides non-hierarchy edges in mind map and tree and keeps them on the graph", () => {
    const graph = withSupports(fixtureGraph);
    const before = structuredClone(graph);

    expect(xyflowAdapter.toView({ mode: "mind_map", graph }).edges).toHaveLength(1);
    expect(xyflowAdapter.toView({ mode: "tree", graph }).edges).toHaveLength(1);
    expect(xyflowAdapter.toView({ mode: "knowledge_graph", graph }).edges).toHaveLength(
      2,
    );
    const cards = xyflowAdapter.toView({ mode: "concept_cards", graph });
    expect(cards.edges).toHaveLength(0);
    expect(cards.nodes[0]?.data.links).toHaveLength(2);

    expect(graph).toEqual(before);
    expect(graph.edges).toHaveLength(2);
  });

  it("uses a stored position and leaves domain nodes free of view fields", () => {
    const view = xyflowAdapter.toView({ mode: "knowledge_graph", graph: fixtureGraph });
    const placed = view.nodes.find((node) => node.id === PHOTOSYNTHESIS);
    const missing = view.nodes.find((node) => node.id === CHLOROPHYLL);
    expect(placed?.position).toEqual({ x: 0, y: 0 });
    expect(missing?.position.y).toBeGreaterThan(0);
  });

  it("copies a selection instead of aliasing the caller's arrays", () => {
    const nodeIds = [PHOTOSYNTHESIS];
    const edgeIds = [PARENT_EDGE];
    const selection = xyflowAdapter.toSelection(nodeIds, edgeIds);
    selection.nodeIds.push("extra");
    selection.edgeIds.push("extra");
    expect(nodeIds).toEqual([PHOTOSYNTHESIS]);
    expect(edgeIds).toEqual([PARENT_EDGE]);
  });

  it("keeps the same graph object when the mode changes", () => {
    const projected = projectModeSwitch(fixtureGraph, {
      projectId: fixtureGraph.projectId,
      from: "knowledge_graph",
      to: "mind_map",
      selectedNodeId: PHOTOSYNTHESIS,
    });
    expect(projected.model.graph).toBe(fixtureGraph);
    expect(projected.model.mode).toBe("mind_map");
    expect(projected.selection).toEqual({ nodeIds: [PHOTOSYNTHESIS], edgeIds: [] });
    expect(fixtureGraph.nodes).toHaveLength(2);
    expect(fixtureGraph.edges).toHaveLength(1);
    expect(fixtureGraph.layouts).toHaveLength(1);
  });

  it("drops a selection that is not in the graph", () => {
    const projected = projectModeSwitch(fixtureGraph, {
      projectId: fixtureGraph.projectId,
      from: "tree",
      to: "concept_cards",
      selectedNodeId: "99999999-9999-4999-8999-999999999999",
    });
    expect(projected.model.graph).toBe(fixtureGraph);
    expect(projected.selection).toEqual({ nodeIds: [], edgeIds: [] });
  });

  it("aims mind-map handles toward the other node", () => {
    const view = xyflowAdapter.toView({ mode: "mind_map", graph: fixtureGraph });
    const nodes = view.nodes.map((node) =>
      node.id === PHOTOSYNTHESIS
        ? { ...node, position: { x: 0, y: 0 } }
        : { ...node, position: { x: 420, y: 12 } },
    );
    const oriented = orientConnectorSides(nodes, view.edges);
    expect(oriented[0]?.sourceHandle).toBe("source-right");
    expect(oriented[0]?.targetHandle).toBe("target-left");
    expect(fixtureGraph.edges[0]?.sourceNodeId).toBe(PHOTOSYNTHESIS);
  });

  it("applies layout positions onto view nodes only", () => {
    const view = xyflowAdapter.toView({ mode: "tree", graph: fixtureGraph });
    const original = view.nodes[1]?.position;
    const moved: GraphFlowNode[] = applyLayoutPositions(view.nodes, {
      mode: "tree",
      positions: [
        {
          nodeId: CHLOROPHYLL,
          viewMode: "tree",
          x: 40,
          y: 120,
          width: 280,
          height: 108,
        },
      ],
    });
    expect(moved.find((node) => node.id === CHLOROPHYLL)?.position).toEqual({
      x: 40,
      y: 120,
    });
    expect(view.nodes[1]?.position).toEqual(original);
    expect(fixtureGraph.layouts).toHaveLength(1);
    expect(fixtureGraph.layouts[0]?.viewMode).toBe("knowledge_graph");
  });
});

function withSupports(graph: typeof fixtureGraph) {
  const edge = graph.edges[0];
  if (!edge) {
    throw new Error("fixture edge missing");
  }
  return parseKnowledgeGraph({
    ...graph,
    edges: [
      ...graph.edges,
      {
        ...edge,
        id: "66666666-6666-4666-8666-666666666666",
        relation: "supports",
        label: "pigment",
      },
    ],
  });
}
