import { describe, expect, it } from "vitest";
import { WeivGraphError } from "@/contracts/errors";
import type { KnowledgeGraph } from "@/domain";
import { createHistory, removeNode, undo } from "@/domain/graph/apply";
import { fixtureGraph } from "./fixture";
import {
  addChild,
  createEdge,
  defaultRelation,
  deleteConfirmation,
  deleteSelection,
  describeNode,
  duplicateSelection,
  labelEdge,
  moveNodes,
  relateEdge,
  renameNode,
} from "./editor-commands";

const PHOTO = "22222222-2222-4222-8222-222222222222";
const CHLORO = "33333333-3333-4333-8333-333333333333";
const EDGE = "44444444-4444-4444-8444-444444444444";
const CHILD = "55555555-5555-4555-8555-555555555555";
const CHILD_EDGE = "66666666-6666-4666-8666-666666666666";
const COPY_NODE = "77777777-7777-4777-8777-777777777777";
const COPY_OTHER = "88888888-8888-4888-8888-888888888888";
const COPY_EDGE = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const LINK = "99999999-9999-4999-8999-999999999999";
const NOW = "2026-02-02T00:00:00.000Z";

function content(graph: KnowledgeGraph) {
  return {
    nodes: graph.nodes,
    edges: graph.edges,
    layouts: graph.layouts,
  };
}

describe("graph editor commands", () => {
  it("renames and describes a node in one undo step without touching the fixture", () => {
    const before = structuredClone(fixtureGraph);
    const history = createHistory(fixtureGraph);
    expect(renameNode(history, PHOTO, "  Photosynthesis  ")).toBe(history);

    const renamed = renameNode(history, PHOTO, " Light reaction ");
    expect(renamed.graph.nodes.find((node) => node.id === PHOTO)?.label).toBe(
      "Light reaction",
    );
    expect(renamed.past).toHaveLength(1);
    expect(renamed.graph.revision).toBe(history.graph.revision + 1);

    const described = describeNode(renamed, CHLORO, " Green pigment ");
    expect(described.graph.nodes.find((node) => node.id === CHLORO)?.summary).toBe(
      "Green pigment",
    );
    const cleared = describeNode(described, PHOTO, "   ");
    expect(cleared.graph.nodes.find((node) => node.id === PHOTO)?.summary).toBeNull();

    const restored = undo(undo(undo(cleared)));
    expect(restored.graph.nodes.find((node) => node.id === PHOTO)?.label).toBe(
      "Photosynthesis",
    );
    expect(fixtureGraph).toEqual(before);
  });

  it("rejects an empty name and a missing node without changing history", () => {
    const history = createHistory(fixtureGraph);
    expect(() => renameNode(history, PHOTO, "   ")).toThrow(WeivGraphError);
    expect(() => renameNode(history, CHILD, "Leaf")).toThrow(WeivGraphError);
    expect(history.past).toHaveLength(0);
    expect(history.graph.nodes).toHaveLength(2);
  });

  it("adds a child beside the parent and restores it in one undo", () => {
    const history = createHistory(fixtureGraph);
    const next = addChild(history, {
      parentId: PHOTO,
      childId: CHILD,
      edgeId: CHILD_EDGE,
      now: NOW,
      mode: "knowledge_graph",
      parentPosition: { x: 10, y: 20 },
    });
    const child = next.graph.nodes.find((node) => node.id === CHILD);
    expect(child?.label).toBe("New concept");
    expect(child?.origin).toBe("user");
    const edge = next.graph.edges.find((item) => item.id === CHILD_EDGE);
    expect(edge).toMatchObject({
      sourceNodeId: PHOTO,
      targetNodeId: CHILD,
      relation: "parent_of",
    });
    expect(
      next.graph.layouts.find(
        (layout) => layout.nodeId === CHILD && layout.viewMode === "knowledge_graph",
      ),
    ).toMatchObject({ x: 10 + 280 + 48, y: 20 });
    expect(next.past).toHaveLength(1);

    const restored = undo(next);
    expect(content(restored.graph)).toEqual(content(history.graph));
  });

  it("duplicates the induced subgraph once and places the copy from the view position", () => {
    const history = createHistory(fixtureGraph);
    let cursor = 0;
    const nextIds = [COPY_NODE, COPY_OTHER, COPY_EDGE];
    const duplicated = duplicateSelection(history, {
      nodeIds: [PHOTO, CHLORO],
      nextId: () => {
        const id = nextIds[cursor];
        cursor += 1;
        if (!id) {
          throw new Error("test ran out of ids");
        }
        return id;
      },
      now: NOW,
      mode: "knowledge_graph",
      positions: {
        [PHOTO]: { x: 0, y: 0 },
        [CHLORO]: { x: 10, y: 20 },
      },
    });
    expect(duplicated.nodeIds).toEqual([COPY_NODE, COPY_OTHER]);
    expect(duplicated.history.past).toHaveLength(1);
    expect(duplicated.history.graph.nodes.map((node) => node.label)).toEqual([
      "Photosynthesis",
      "Chlorophyll",
      "Photosynthesis copy",
      "Chlorophyll copy",
    ]);
    expect(duplicated.history.graph.edges).toHaveLength(2);
    expect(
      duplicated.history.graph.layouts.find((layout) => layout.nodeId === COPY_OTHER),
    ).toMatchObject({ x: 338, y: 176, viewMode: "knowledge_graph" });

    const restored = undo(duplicated.history);
    expect(content(restored.graph)).toEqual(content(history.graph));
  });

  it("stores a drag on the current view and ignores an unchanged position", () => {
    const history = createHistory(fixtureGraph);
    const moved = moveNodes(history, "tree", [
      { nodeId: PHOTO, x: 12, y: 40 },
      { nodeId: CHLORO, x: 12, y: 180 },
    ]);
    expect(moved.past).toHaveLength(1);
    expect(moved.graph.layouts).toContainEqual(
      expect.objectContaining({ nodeId: CHLORO, viewMode: "tree", x: 12, y: 180 }),
    );
    expect(moveNodes(moved, "knowledge_graph", [{ nodeId: PHOTO, x: 0, y: 0 }])).toBe(
      moved,
    );
    const restored = undo(moved);
    expect(content(restored.graph)).toEqual(content(history.graph));
  });

  it("deletes nodes and links in one undo step", () => {
    const history = createHistory(fixtureGraph);
    const viaDomain = removeNode(history.graph, PHOTO);
    const viaEditor = deleteSelection(history, { nodeIds: [PHOTO], edgeIds: [] });
    expect(content(viaEditor.graph)).toEqual(content(viaDomain));
    expect(viaEditor.past).toHaveLength(1);
    expect(undo(viaEditor).graph.nodes).toHaveLength(2);
    expect(undo(viaEditor).graph.edges).toHaveLength(1);

    const edgeOnly = deleteSelection(history, { nodeIds: [], edgeIds: [EDGE] });
    expect(edgeOnly.graph.nodes).toHaveLength(2);
    expect(edgeOnly.graph.edges).toHaveLength(0);
    expect(
      deleteConfirmation(history.graph, { nodeIds: [PHOTO], edgeIds: [] }),
    ).toContain("Photosynthesis");
    expect(deleteConfirmation(history.graph, { nodeIds: [], edgeIds: [EDGE] })).toContain(
      "Chlorophyll",
    );
  });

  it("creates a link, edits its label and relation, and rejects a second parent", () => {
    const history = createHistory(fixtureGraph);
    expect(defaultRelation("knowledge_graph", history.graph, CHLORO)).toBe("related_to");
    expect(defaultRelation("tree", history.graph, PHOTO)).toBe("parent_of");
    expect(defaultRelation("tree", history.graph, CHLORO)).toBe("related_to");

    const linked = createEdge(history, {
      id: LINK,
      sourceNodeId: CHLORO,
      targetNodeId: PHOTO,
      relation: "supports",
      now: NOW,
      label: "pigment",
    });
    expect(linked.graph.edges.find((edge) => edge.id === LINK)?.label).toBe("pigment");
    const relabeled = labelEdge(linked, LINK, "  ");
    expect(relabeled.graph.edges.find((edge) => edge.id === LINK)?.label).toBeNull();
    const related = relateEdge(relabeled, EDGE, "supports");
    expect(related.graph.edges.find((edge) => edge.id === EDGE)?.relation).toBe(
      "supports",
    );

    expect(() =>
      createEdge(history, {
        id: LINK,
        sourceNodeId: CHLORO,
        targetNodeId: CHLORO,
        relation: "related_to",
        now: NOW,
      }),
    ).toThrow(WeivGraphError);
    expect(() =>
      createEdge(history, {
        id: LINK,
        sourceNodeId: PHOTO,
        targetNodeId: CHLORO,
        relation: "parent_of",
        now: NOW,
      }),
    ).toThrow(WeivGraphError);
    expect(history.past).toHaveLength(0);
  });
});
