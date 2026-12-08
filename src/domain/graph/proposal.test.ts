import { describe, expect, it } from "vitest";
import { applyPatch, commit, createHistory, undo } from "./apply";
import { diffGraphOps } from "./diff";
import { proposalToPatchOps } from "./proposal";
import type { KnowledgeGraph } from "./schema";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const NOW = "2026-12-08T10:00:00.000Z";

function emptyGraph(): KnowledgeGraph {
  return {
    projectId: PROJECT_ID,
    revision: 0,
    nodes: [],
    edges: [],
    layouts: [],
  };
}

function makeUuidSeq(): () => string {
  let counter = 0;
  return () => {
    counter += 1;
    const hex = counter.toString(16).padStart(12, "0");
    return `00000000-0000-4000-8000-${hex}`;
  };
}

describe("proposalToPatchOps and diffGraphOps", () => {
  it("converts a proposal into atomic patch ops and round-trips through applyPatch", () => {
    const graph = emptyGraph();
    const built = proposalToPatchOps(
      graph,
      {
        nodes: [
          {
            tempId: "tmp_root",
            label: "Photosynthesis",
            summary: "Converts light to chemical energy",
            kind: "concept",
            props: {},
            sourceIds: [],
          },
          {
            tempId: "tmp_child",
            label: "Chloroplast",
            summary: null,
            kind: "concept",
            props: {},
            sourceIds: [],
          },
        ],
        edges: [
          {
            tempId: "tmp_e1",
            sourceRef: "tmp_root",
            targetRef: "tmp_child",
            relation: "parent_of",
            label: "occurs in",
            weight: 0.9,
            props: {},
          },
        ],
        removedNodeIds: [],
        removedEdgeIds: [],
        notes: "Generated",
      },
      { nextId: makeUuidSeq(), now: NOW },
    );

    expect(built.createdNodeIds).toHaveLength(2);
    expect(built.createdEdgeIds).toHaveLength(1);
    expect(built.warnings).toEqual([]);

    const history = commit(createHistory(graph), {
      projectId: PROJECT_ID,
      baseRevision: 0,
      ops: built.ops,
    });

    expect(history.graph.nodes.map((n) => n.label)).toEqual(["Photosynthesis", "Chloroplast"]);
    expect(history.graph.edges[0]?.relation).toBe("parent_of");

    const diffOps = diffGraphOps(graph, history.graph);
    const replayed = applyPatch(graph, {
      projectId: PROJECT_ID,
      baseRevision: 0,
      ops: diffOps,
    });
    expect(replayed.nodes).toEqual(history.graph.nodes);
    expect(replayed.edges).toEqual(history.graph.edges);
  });

  it("demotes a second parent_of edge onto the same child and supports partial selection", () => {
    const nextId = makeUuidSeq();
    const base = proposalToPatchOps(
      emptyGraph(),
      {
        nodes: [
          { tempId: "tmp_a", label: "A", summary: null, kind: "concept", props: {}, sourceIds: [] },
          { tempId: "tmp_b", label: "B", summary: null, kind: "concept", props: {}, sourceIds: [] },
          { tempId: "tmp_c", label: "C", summary: null, kind: "concept", props: {}, sourceIds: [] },
          { tempId: "tmp_skip", label: "Skip", summary: null, kind: "fact", props: {}, sourceIds: [] },
        ],
        edges: [
          {
            tempId: "tmp_e1",
            sourceRef: "tmp_a",
            targetRef: "tmp_c",
            relation: "parent_of",
            label: null,
            weight: null,
            props: {},
          },
          {
            tempId: "tmp_e2",
            sourceRef: "tmp_b",
            targetRef: "tmp_c",
            relation: "parent_of",
            label: null,
            weight: null,
            props: {},
          },
          {
            tempId: "tmp_e3",
            sourceRef: "tmp_a",
            targetRef: "tmp_skip",
            relation: "related_to",
            label: null,
            weight: null,
            props: {},
          },
        ],
        removedNodeIds: [],
        removedEdgeIds: [],
        notes: null,
      },
      {
        nextId,
        now: NOW,
        selection: {
          nodeTempIds: new Set(["tmp_a", "tmp_b", "tmp_c"]),
        },
      },
    );

    expect(base.createdNodeIds).toHaveLength(3);
    expect(base.createdEdgeIds).toHaveLength(2);
    expect(base.warnings.length).toBeGreaterThan(0);

    const applied = applyPatch(emptyGraph(), {
      projectId: PROJECT_ID,
      baseRevision: 0,
      ops: base.ops,
    });
    expect(applied.edges.map((e) => e.relation)).toEqual(["parent_of", "related_to"]);
  });

  it("removes connected and positioned nodes cleanly in simplify proposals and restores them on undo", () => {
    const n1 = "00000000-0000-4000-8000-000000000001";
    const n2 = "00000000-0000-4000-8000-000000000002";
    const e1 = "00000000-0000-4000-8000-000000000011";
    const initial: KnowledgeGraph = {
      projectId: PROJECT_ID,
      revision: 1,
      nodes: [
        {
          id: n1,
          projectId: PROJECT_ID,
          label: "Keep",
          summary: null,
          kind: "concept",
          props: {},
          sourceIds: [],
          origin: "user",
          createdAt: NOW,
          updatedAt: NOW,
        },
        {
          id: n2,
          projectId: PROJECT_ID,
          label: "Duplicate Noise",
          summary: null,
          kind: "concept",
          props: {},
          sourceIds: [],
          origin: "ai",
          createdAt: NOW,
          updatedAt: NOW,
        },
      ],
      edges: [
        {
          id: e1,
          projectId: PROJECT_ID,
          sourceNodeId: n1,
          targetNodeId: n2,
          relation: "parent_of",
          label: null,
          weight: null,
          props: {},
          sourceIds: [],
          origin: "ai",
          createdAt: NOW,
          updatedAt: NOW,
        },
      ],
      layouts: [
        {
          nodeId: n2,
          viewMode: "knowledge_graph",
          x: 120,
          y: 80,
          width: null,
          height: null,
        },
      ],
    };

    const built = proposalToPatchOps(
      initial,
      {
        nodes: [],
        edges: [],
        removedNodeIds: [n2],
        removedEdgeIds: [],
        notes: "Removed duplicate node",
      },
      { nextId: makeUuidSeq(), now: NOW },
    );

    const committed = commit(createHistory(initial), {
      projectId: PROJECT_ID,
      baseRevision: 1,
      ops: built.ops,
    });
    expect(committed.graph.nodes.map((n) => n.id)).toEqual([n1]);
    expect(committed.graph.edges).toEqual([]);
    expect(committed.graph.layouts).toEqual([]);

    const restored = undo(committed);
    expect(restored.graph.nodes.map((n) => n.id)).toEqual([n1, n2]);
    expect(restored.graph.edges.map((e) => e.id)).toEqual([e1]);
    expect(restored.graph.layouts).toHaveLength(1);
  });
});
