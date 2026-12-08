import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { WeivGraphError } from "@/contracts/errors";
import type { AppErrorCode } from "@/contracts/errors";
import { LIMITS } from "@/domain/limits";
import {
  addEdge,
  addNode,
  applyPatch,
  canRedo,
  canUndo,
  commit,
  connect,
  createHistory,
  disconnect,
  duplicate,
  filter,
  group,
  redo,
  removeEdge,
  removeNode,
  search,
  undo,
  ungroup,
  updateEdge,
  updateNode,
  type GraphHistory,
} from "./apply";
import { knowledgeGraphSchema, type ConceptNode, type KnowledgeGraph } from "./schema";

const fixturePath = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../../tests/fixtures/graph/valid-graph.json",
);

const PROJECT = "11111111-1111-4111-8111-111111111111";
const PHOTO = "22222222-2222-4222-8222-222222222222";
const CHLORO = "33333333-3333-4333-8333-333333333333";
const PARENT_EDGE = "44444444-4444-4444-8444-444444444444";
const NOW = "2026-02-01T00:00:00.000Z";
const NODE_A = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const NODE_B = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
const NODE_C = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const EDGE_A = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
const EDGE_B = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
const EDGE_C = "ffffffff-ffff-4fff-8fff-ffffffffffff";

function loadFixture(): KnowledgeGraph {
  const parsed: unknown = JSON.parse(readFileSync(fixturePath, "utf8"));
  const result = knowledgeGraphSchema.safeParse(parsed);
  if (!result.success) {
    throw new Error(result.error.message);
  }
  return result.data;
}

function makeNode(
  id: string,
  label: string,
  patch: Partial<ConceptNode> = {},
): ConceptNode {
  return {
    id,
    projectId: PROJECT,
    label,
    summary: null,
    kind: "concept",
    props: {},
    sourceIds: [],
    origin: "user",
    createdAt: NOW,
    updatedAt: NOW,
    ...patch,
  };
}

function capture(run: () => unknown): WeivGraphError {
  try {
    run();
  } catch (error) {
    expect(error).toBeInstanceOf(WeivGraphError);
    return error as WeivGraphError;
  }
  throw new Error("expected WeivGraphError");
}

function expectError(run: () => unknown, code: AppErrorCode, message: string): void {
  const error = capture(run);
  expect(error.code).toBe(code);
  expect(error.message).toContain(message);
}

function members(graph: KnowledgeGraph) {
  return {
    projectId: graph.projectId,
    nodes: graph.nodes,
    edges: graph.edges,
    layouts: graph.layouts,
  };
}

function idSource(ids: readonly string[]): () => string {
  const queue = [...ids];
  return () => {
    const id = queue.shift();
    if (!id) {
      throw new Error("nextId was called too often");
    }
    return id;
  };
}

describe("node and edge edits", () => {
  it("adds, updates, and removes a node without mutating the input", () => {
    const graph = loadFixture();
    const snapshot = structuredClone(graph);
    const added = addNode(
      graph,
      makeNode(NODE_A, "Water", { kind: "fact", summary: "H2O" }),
    );
    expect(graph).toEqual(snapshot);
    expect(added.revision).toBe(graph.revision + 1);
    expect(added.nodes.map((node) => node.id)).toContain(NODE_A);

    const updated = updateNode(added, NODE_A, { label: "Water cycle", kind: "concept" });
    const water = updated.nodes.find((node) => node.id === NODE_A);
    expect(water?.label).toBe("Water cycle");
    expect(water?.kind).toBe("concept");
    expect(water?.updatedAt).toBe(NOW);

    const removed = removeNode(updated, NODE_A);
    expect(removed.nodes.map((node) => node.id)).not.toContain(NODE_A);
    expect(members(removed).nodes.map((node) => node.id)).toEqual([PHOTO, CHLORO]);
  });

  it("removes incident edges and layouts with the node", () => {
    const graph = loadFixture();
    const removed = removeNode(graph, PHOTO);
    expect(removed.nodes.map((node) => node.id)).toEqual([CHLORO]);
    expect(removed.edges).toEqual([]);
    expect(removed.layouts).toEqual([]);
  });

  it("rejects a delete_node op that would leave a dangling edge", () => {
    const graph = loadFixture();
    expectError(
      () =>
        applyPatch(graph, {
          projectId: PROJECT,
          baseRevision: graph.revision,
          ops: [{ op: "delete_node", nodeId: PHOTO }],
        }),
      "validation",
      "Edge endpoint is not in the graph",
    );
  });

  it("rejects a stale revision and a mismatched project", () => {
    const graph = loadFixture();
    const stale = capture(() =>
      applyPatch(graph, {
        projectId: PROJECT,
        baseRevision: graph.revision + 3,
        ops: [{ op: "delete_edge", edgeId: PARENT_EDGE }],
      }),
    );
    expect(stale.code).toBe("conflict");
    expect(stale.details).toMatchObject({ revision: graph.revision });
    expect(graph.revision).toBe(1);

    expectError(
      () =>
        applyPatch(graph, {
          projectId: NODE_A,
          baseRevision: graph.revision,
          ops: [{ op: "delete_edge", edgeId: PARENT_EDGE }],
        }),
      "validation",
      "projectId",
    );
  });

  it("rejects duplicate ids, empty updates, and React Flow fields", () => {
    const graph = loadFixture();
    const existing = graph.nodes[0];
    expect(existing).toBeDefined();
    expectError(
      () => addNode(graph, { ...existing, label: "Copy" }),
      "conflict",
      "already exists",
    );
    expectError(() => updateNode(graph, PHOTO, {}), "validation", "Node patch is empty");
    expectError(
      () =>
        addNode(graph, {
          ...makeNode(NODE_A, "Water"),
          position: { x: 1, y: 2 },
        } as ConceptNode),
      "validation",
      "position",
    );
    expectError(
      () => updateNode(graph, NODE_B, { label: "Missing" }),
      "not_found",
      NODE_B,
    );
    expectError(() => removeNode(graph, NODE_B), "not_found", NODE_B);
  });

  it("rejects a node whose project id does not match", () => {
    const graph = loadFixture();
    expectError(
      () => addNode(graph, makeNode(NODE_A, "Water", { projectId: NODE_B })),
      "validation",
      "projectId",
    );
  });

  it("adds, updates, and removes an edge", () => {
    const graph = loadFixture();
    const withFact = addNode(graph, makeNode(NODE_A, "Green color", { kind: "fact" }));
    const linked = addEdge(withFact, {
      id: EDGE_A,
      projectId: PROJECT,
      sourceNodeId: CHLORO,
      targetNodeId: NODE_A,
      relation: "supports",
      label: "pigment",
      weight: 0.5,
      props: {},
      sourceIds: [],
      origin: "user",
      createdAt: NOW,
      updatedAt: NOW,
    });
    expect(linked.edges).toHaveLength(2);

    const renamed = updateEdge(linked, EDGE_A, { label: "color", weight: 1 });
    expect(renamed.edges.find((edge) => edge.id === EDGE_A)?.label).toBe("color");
    expect(renamed.edges.find((edge) => edge.id === EDGE_A)?.updatedAt).toBe(NOW);

    const unlinked = removeEdge(renamed, EDGE_A);
    expect(unlinked.edges.map((edge) => edge.id)).toEqual([PARENT_EDGE]);
  });

  it("rejects a second hierarchy parent, a cycle, a self-edge, and a duplicate relation", () => {
    const graph = loadFixture();
    const withLight = addNode(graph, makeNode(NODE_A, "Light"));
    expectError(
      () =>
        connect(withLight, {
          id: EDGE_A,
          sourceNodeId: NODE_A,
          targetNodeId: CHLORO,
          relation: "parent_of",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "more than one parent_of parent",
    );
    expectError(
      () =>
        connect(graph, {
          id: EDGE_A,
          sourceNodeId: CHLORO,
          targetNodeId: PHOTO,
          relation: "parent_of",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "acyclic",
    );
    expectError(
      () =>
        connect(graph, {
          id: EDGE_A,
          sourceNodeId: PHOTO,
          targetNodeId: PHOTO,
          relation: "related_to",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "Self-edges",
    );
    expectError(
      () =>
        connect(graph, {
          id: EDGE_A,
          sourceNodeId: PHOTO,
          targetNodeId: CHLORO,
          relation: "parent_of",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "Duplicate edge",
    );
    expectError(
      () =>
        connect(graph, {
          id: EDGE_A,
          sourceNodeId: PHOTO,
          targetNodeId: NODE_B,
          relation: "related_to",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "endpoint",
    );
  });

  it("rejects an unknown relation and a colliding edge id", () => {
    const graph = loadFixture();
    expectError(
      () =>
        connect(graph, {
          id: EDGE_A,
          sourceNodeId: PHOTO,
          targetNodeId: CHLORO,
          relation: "causes" as "related_to",
          createdAt: NOW,
          updatedAt: NOW,
        }),
      "validation",
      "causes",
    );
    expectError(
      () =>
        addEdge(graph, {
          ...graph.edges[0],
          id: PARENT_EDGE,
          relation: "related_to",
        } as NonNullable<(typeof graph.edges)[number]>),
      "conflict",
      "already exists",
    );
  });

  it("replaces props instead of merging them", () => {
    const graph = loadFixture();
    const added = addNode(graph, makeNode(NODE_A, "Water", { props: { a: 1 } }));
    const updated = updateNode(added, NODE_A, { props: { b: 2 } });
    expect(updated.nodes.find((node) => node.id === NODE_A)?.props).toEqual({ b: 2 });
  });
});

describe("connect and disconnect", () => {
  it("connects two nodes and disconnects that direction only", () => {
    const graph = loadFixture();
    const forward = connect(graph, {
      id: EDGE_A,
      sourceNodeId: CHLORO,
      targetNodeId: PHOTO,
      relation: "related_to",
      createdAt: NOW,
      updatedAt: NOW,
    });
    const both = connect(forward, {
      id: EDGE_B,
      sourceNodeId: PHOTO,
      targetNodeId: CHLORO,
      relation: "related_to",
      label: "contains",
      createdAt: NOW,
      updatedAt: NOW,
    });
    const severed = disconnect(both, {
      sourceNodeId: CHLORO,
      targetNodeId: PHOTO,
      relation: "related_to",
    });
    expect(severed.edges.map((edge) => edge.id).sort()).toEqual(
      [EDGE_B, PARENT_EDGE].sort(),
    );
    expectError(
      () => disconnect(graph, { sourceNodeId: CHLORO, targetNodeId: PHOTO }),
      "not_found",
      "No matching edge",
    );
  });
});

describe("duplicate, group, and ungroup", () => {
  it("duplicates the induced subgraph and offsets layouts", () => {
    const graph = loadFixture();
    const withFact = addNode(graph, makeNode(NODE_A, "Green color", { kind: "fact" }));
    const linked = connect(withFact, {
      id: EDGE_A,
      sourceNodeId: CHLORO,
      targetNodeId: NODE_A,
      relation: "supports",
      createdAt: NOW,
      updatedAt: NOW,
    });
    const copied = duplicate(linked, {
      nodeIds: [PHOTO, CHLORO],
      nextId: idSource([NODE_B, NODE_C, EDGE_B]),
      now: NOW,
    });
    const copyPhoto = copied.nodes.find((node) => node.id === NODE_B);
    const copyChloro = copied.nodes.find((node) => node.id === NODE_C);
    expect(copyPhoto?.label).toBe("Photosynthesis copy");
    expect(copyChloro?.label).toBe("Chlorophyll copy");
    const copyEdge = copied.edges.find((edge) => edge.id === EDGE_B);
    expect(copyEdge).toMatchObject({
      sourceNodeId: NODE_B,
      targetNodeId: NODE_C,
      relation: "parent_of",
    });
    expect(
      copied.edges.some(
        (edge) => edge.relation === "supports" && edge.sourceNodeId === NODE_C,
      ),
    ).toBe(false);
    expect(copied.layouts).toContainEqual({
      nodeId: NODE_B,
      viewMode: "knowledge_graph",
      x: 32,
      y: 32,
      width: null,
      height: null,
    });
  });

  it("truncates a duplicated label at the node limit", () => {
    const graph = loadFixture();
    const long = "L".repeat(LIMITS.nodeLabelMax);
    const added = addNode(graph, makeNode(NODE_A, long));
    const copied = duplicate(added, {
      nodeIds: [NODE_A],
      nextId: idSource([NODE_B]),
      now: NOW,
    });
    const label = copied.nodes.find((node) => node.id === NODE_B)?.label ?? "";
    expect(label.length).toBeLessThanOrEqual(LIMITS.nodeLabelMax);
    expect(label.startsWith("L")).toBe(true);
  });

  it("wraps a child under a new group and ungroups it back into the parent", () => {
    const graph = loadFixture();
    const grouped = group(graph, {
      nodeIds: [CHLORO],
      group: makeNode(NODE_A, "Pigments"),
      nextId: idSource([EDGE_A, EDGE_B]),
    });
    expect(grouped.edges).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          id: EDGE_A,
          sourceNodeId: PHOTO,
          targetNodeId: NODE_A,
          relation: "parent_of",
        }),
        expect.objectContaining({
          id: EDGE_B,
          sourceNodeId: NODE_A,
          targetNodeId: CHLORO,
          relation: "parent_of",
        }),
      ]),
    );
    expect(grouped.edges.some((edge) => edge.id === PARENT_EDGE)).toBe(false);

    const flat = ungroup(grouped, {
      nodeId: NODE_A,
      nextId: idSource([EDGE_C]),
      now: NOW,
    });
    expect(flat.nodes.map((node) => node.id)).toEqual([PHOTO, CHLORO]);
    expect(flat.edges).toEqual([
      expect.objectContaining({
        id: EDGE_C,
        sourceNodeId: PHOTO,
        targetNodeId: CHLORO,
        relation: "parent_of",
      }),
    ]);
  });

  it("keeps an internal hierarchy when the whole branch is grouped", () => {
    const graph = loadFixture();
    const grouped = group(graph, {
      nodeIds: [PHOTO, CHLORO],
      group: makeNode(NODE_A, "Plants"),
      nextId: idSource([EDGE_A]),
    });
    expect(
      grouped.edges.map((edge) => [edge.sourceNodeId, edge.targetNodeId, edge.relation]),
    ).toEqual([
      [PHOTO, CHLORO, "parent_of"],
      [NODE_A, PHOTO, "parent_of"],
    ]);
    const flat = ungroup(grouped, {
      nodeId: NODE_A,
      nextId: idSource([]),
      now: NOW,
    });
    expect(flat.edges.map((edge) => edge.id)).toEqual([PARENT_EDGE]);
    expect(flat.nodes.map((node) => node.id)).toEqual([PHOTO, CHLORO]);
  });

  it("rejects a group that contains itself and an ungroup of a leaf", () => {
    const graph = loadFixture();
    expectError(
      () =>
        group(graph, {
          nodeIds: [NODE_A],
          group: makeNode(NODE_A, "Loop"),
          nextId: idSource([]),
        }),
      "validation",
      "member of the selection",
    );
    expectError(
      () => ungroup(graph, { nodeId: CHLORO, nextId: idSource([]), now: NOW }),
      "validation",
      "no children",
    );
    expectError(
      () => duplicate(graph, { nodeIds: [], nextId: idSource([]), now: NOW }),
      "validation",
      "at least one node",
    );
    expectError(
      () => duplicate(graph, { nodeIds: [NODE_B], nextId: idSource([NODE_A]), now: NOW }),
      "not_found",
      NODE_B,
    );
  });
});

describe("search and filter", () => {
  it("finds nodes and edges by text and ignores props", () => {
    const graph = addNode(
      loadFixture(),
      makeNode(NODE_A, "Note", { props: { alias: "xyzzy" } }),
    );
    expect(search(graph, "   ")).toEqual([]);
    expect(
      search(graph, "CHLORO").map((hit) =>
        hit.match === "node" ? hit.node.id : hit.edge.id,
      ),
    ).toEqual([CHLORO]);
    expect(search(graph, "parent").every((hit) => hit.match === "edge")).toBe(true);
    expect(search(graph, "concept").every((hit) => hit.match === "node")).toBe(true);
    expect(search(graph, "xyzzy")).toEqual([]);
    expect(search(graph, "(nope")).toEqual([]);
  });

  it("returns a projection and leaves revision and the source graph alone", () => {
    const graph = loadFixture();
    const snapshot = structuredClone(graph);
    const byText = filter(graph, { text: "photo" });
    expect(graph).toEqual(snapshot);
    expect(byText.revision).toBe(graph.revision);
    expect(byText.nodes.map((node) => node.id)).toEqual([PHOTO]);
    expect(byText.edges).toEqual([]);
    expect(byText.layouts).toHaveLength(1);

    const byRelation = filter(graph, { relations: ["supports"] });
    expect(byRelation.nodes).toHaveLength(2);
    expect(byRelation.edges).toEqual([]);

    const people = filter(graph, { kinds: ["person"] });
    expect(people.nodes).toEqual([]);
    expect(people.layouts).toEqual([]);

    const imported = filter(graph, { origins: ["import"] });
    expect(imported.nodes).toEqual([]);

    expectError(
      () => filter(graph, { kinds: ["place" as "person"] }),
      "validation",
      "node kind",
    );
    expectError(
      () => filter(graph, { relations: ["causes" as "related_to"] }),
      "validation",
      "relation",
    );
  });
});

describe("undo and redo", () => {
  it("restores content and only increases revision", () => {
    const graph = loadFixture();
    let history: GraphHistory = createHistory(graph);
    expect(canUndo(history)).toBe(false);
    history = addNode(history, makeNode(NODE_A, "Water", { props: { a: 1 } }));
    history = updateNode(history, NODE_A, { props: { b: 2 }, label: "Water cycle" });
    expect(history.graph.revision).toBe(3);
    expect(canUndo(history)).toBe(true);

    const undoneUpdate = undo(history);
    expect(undoneUpdate.graph.revision).toBe(4);
    expect(undoneUpdate.graph.nodes.find((node) => node.id === NODE_A)?.props).toEqual({
      a: 1,
    });
    expect(canRedo(undoneUpdate)).toBe(true);

    const original = undo(undoneUpdate);
    expect(original.graph.revision).toBe(5);
    expect(members(original.graph)).toEqual(members(graph));

    const redone = redo(redo(original));
    expect(redone.graph.revision).toBe(7);
    expect(redone.graph.nodes.find((node) => node.id === NODE_A)?.label).toBe(
      "Water cycle",
    );
    expect(history.past).toHaveLength(2);
  });

  it("round-trips remove, connect, group, and layout edits", () => {
    let history = createHistory(loadFixture());
    history = removeNode(history, CHLORO);
    history = undo(history);
    expect(history.graph.edges.map((edge) => edge.id)).toEqual([PARENT_EDGE]);
    expect(history.graph.nodes).toHaveLength(2);

    history = connect(history, {
      id: EDGE_A,
      sourceNodeId: CHLORO,
      targetNodeId: PHOTO,
      relation: "derived_from",
      createdAt: NOW,
      updatedAt: NOW,
    });
    history = undo(history);
    expect(history.graph.edges).toHaveLength(1);

    history = group(history, {
      nodeIds: [CHLORO],
      group: makeNode(NODE_A, "Pigments"),
      nextId: idSource([EDGE_A, EDGE_B]),
    });
    history = undo(history);
    expect(members(history.graph).edges).toEqual(members(loadFixture()).edges);
    expect(history.graph.nodes.map((node) => node.id)).toEqual([PHOTO, CHLORO]);

    history = commit(history, {
      projectId: PROJECT,
      baseRevision: history.graph.revision,
      ops: [
        {
          op: "set_layout",
          layout: {
            nodeId: CHLORO,
            viewMode: "tree",
            x: 10,
            y: 12,
            width: 40,
            height: 20,
          },
        },
      ],
    });
    expect(history.graph.layouts).toHaveLength(2);
    history = undo(history);
    expect(history.graph.layouts).toHaveLength(1);
  });

  it("clears redo after a new edit and leaves history unchanged on failure", () => {
    let history = createHistory(loadFixture());
    history = addNode(history, makeNode(NODE_A, "Water"));
    const undone = undo(history);
    const edited = updateNode(undone, PHOTO, { label: "Light reaction" });
    expect(canRedo(edited)).toBe(false);
    expectError(() => redo(edited), "conflict", "Nothing to redo");
    expectError(() => undo(createHistory(loadFixture())), "conflict", "Nothing to undo");

    const failed = capture(() =>
      commit(edited, {
        projectId: PROJECT,
        baseRevision: 0,
        ops: [{ op: "delete_edge", edgeId: PARENT_EDGE }],
      }),
    );
    expect(failed.code).toBe("conflict");
    expect(edited.graph.nodes.find((node) => node.id === PHOTO)?.label).toBe(
      "Light reaction",
    );
    expect(edited.past).toHaveLength(1);
  });
});
