import { describe, expect, it } from "vitest";
import { HIERARCHY_RELATION, VIEW_MODES, parseKnowledgeGraph } from "@/domain";
import { fixtureGraph } from "@/features/views/graph/fixture";
import {
  buildLayoutRequest,
  hasCompleteLayout,
  layoutChoiceForMode,
  layoutWithElk,
} from "./index";

describe("layout choice", () => {
  it("picks a different ELK strategy for each view", () => {
    expect(layoutChoiceForMode("mind_map")).toEqual({
      algorithm: "radial",
      direction: "RADIAL",
      edges: "hierarchy",
    });
    expect(layoutChoiceForMode("tree")).toEqual({
      algorithm: "mrtree",
      direction: "DOWN",
      edges: "hierarchy",
    });
    expect(layoutChoiceForMode("knowledge_graph")).toEqual({
      algorithm: "layered",
      direction: "RIGHT",
      edges: "all",
    });
    expect(layoutChoiceForMode("concept_cards")).toEqual({
      algorithm: "rectpacking",
      direction: "DOWN",
      edges: "none",
    });
  });

  it("covers every view mode", () => {
    const modes = VIEW_MODES.map((mode) => layoutChoiceForMode(mode).algorithm);
    expect(new Set(modes).size).toBe(VIEW_MODES.length);
  });

  it("sends hierarchy edges to mind map and tree, every edge to the graph, and none to cards", () => {
    const graph = withSupports(fixtureGraph);
    expect(edgeIds(buildLayoutRequest(graph, "mind_map"))).toEqual([
      fixtureGraph.edges[0]?.id,
    ]);
    expect(edgeIds(buildLayoutRequest(graph, "tree"))).toEqual([
      fixtureGraph.edges[0]?.id,
    ]);
    expect(buildLayoutRequest(graph, "knowledge_graph").edges).toHaveLength(2);
    expect(buildLayoutRequest(graph, "concept_cards").edges).toEqual([]);
    expect(buildLayoutRequest(graph, "tree").edges.every((edge) => edge.source)).toBe(
      true,
    );
    expect(graph.edges.map((edge) => edge.relation)).toEqual([
      HIERARCHY_RELATION,
      "supports",
    ]);
  });

  it("does not treat a partial layout as complete", () => {
    for (const mode of VIEW_MODES) {
      expect(hasCompleteLayout(fixtureGraph, mode)).toBe(false);
    }
  });
});

describe("layoutWithElk", () => {
  it("places the fixture in every mode without changing the graph", async () => {
    const before = structuredClone(fixtureGraph);

    for (const mode of VIEW_MODES) {
      const request = buildLayoutRequest(fixtureGraph, mode);
      const result = await layoutWithElk(request);
      expect(result.mode).toBe(mode);
      expect(result.positions.map((position) => position.nodeId).sort()).toEqual(
        fixtureGraph.nodes.map((node) => node.id).sort(),
      );
      for (const position of result.positions) {
        expect(Number.isFinite(position.x)).toBe(true);
        expect(Number.isFinite(position.y)).toBe(true);
        expect(position.viewMode).toBe(mode);
      }
    }

    expect(fixtureGraph).toEqual(before);
    expect(fixtureGraph.nodes).toHaveLength(2);
    expect(fixtureGraph.edges).toHaveLength(1);
  });

  it("follows the direction chosen for tree and knowledge graph", async () => {
    const parentId = fixtureGraph.nodes[0]?.id;
    const childId = fixtureGraph.nodes[1]?.id;
    expect(parentId).toBeDefined();
    expect(childId).toBeDefined();

    const tree = await layoutWithElk(buildLayoutRequest(fixtureGraph, "tree"));
    const graph = await layoutWithElk(
      buildLayoutRequest(fixtureGraph, "knowledge_graph"),
    );
    const parentTree = tree.positions.find((position) => position.nodeId === parentId);
    const childTree = tree.positions.find((position) => position.nodeId === childId);
    const parentGraph = graph.positions.find((position) => position.nodeId === parentId);
    const childGraph = graph.positions.find((position) => position.nodeId === childId);

    expect(parentTree).toBeDefined();
    expect(childTree).toBeDefined();
    expect(parentGraph).toBeDefined();
    expect(childGraph).toBeDefined();
    expect(childTree!.y).toBeGreaterThan(parentTree!.y);
    expect(childGraph!.x).toBeGreaterThan(parentGraph!.x);
  });

  it("leaves a gap between mind-map nodes so the connector can be read", async () => {
    const result = await layoutWithElk(buildLayoutRequest(fixtureGraph, "mind_map"));
    const [first, second] = result.positions;
    expect(first).toBeDefined();
    expect(second).toBeDefined();
    const gapX = boxGap(first!.x, first!.width ?? 1, second!.x, second!.width ?? 1);
    const gapY = boxGap(first!.y, first!.height ?? 1, second!.y, second!.height ?? 1);
    expect(Math.max(gapX, gapY)).toBeGreaterThanOrEqual(64);
  });

  it("keeps concept cards from overlapping and drops the radial synthetic root", async () => {
    const cards = await layoutWithElk(buildLayoutRequest(fixtureGraph, "concept_cards"));
    const [first, second] = cards.positions;
    expect(first).toBeDefined();
    expect(second).toBeDefined();
    expect(boxesOverlap(first!, second!)).toBe(false);

    const forest = withOrphan(fixtureGraph);
    const radial = await layoutWithElk(buildLayoutRequest(forest, "mind_map"));
    expect(radial.positions).toHaveLength(forest.nodes.length);
    expect(radial.positions.some((position) => position.nodeId.includes("layout"))).toBe(
      false,
    );
  });
});

function edgeIds(request: { edges: { id: string }[] }): string[] {
  return request.edges.map((edge) => edge.id);
}

function boxGap(
  start: number,
  size: number,
  otherStart: number,
  otherSize: number,
): number {
  if (start + size <= otherStart) {
    return otherStart - (start + size);
  }
  if (otherStart + otherSize <= start) {
    return start - (otherStart + otherSize);
  }
  return -(Math.min(start + size, otherStart + otherSize) - Math.max(start, otherStart));
}

function boxesOverlap(
  a: { x: number; y: number; width: number | null; height: number | null },
  b: { x: number; y: number; width: number | null; height: number | null },
): boolean {
  const aw = a.width ?? 1;
  const ah = a.height ?? 1;
  const bw = b.width ?? 1;
  const bh = b.height ?? 1;
  return a.x < b.x + bw && a.x + aw > b.x && a.y < b.y + bh && a.y + ah > b.y;
}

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

function withOrphan(graph: typeof fixtureGraph) {
  const node = graph.nodes[0];
  if (!node) {
    throw new Error("fixture node missing");
  }
  return parseKnowledgeGraph({
    ...graph,
    nodes: [
      ...graph.nodes,
      {
        ...node,
        id: "55555555-5555-4555-8555-555555555555",
        label: "Light",
      },
    ],
  });
}
