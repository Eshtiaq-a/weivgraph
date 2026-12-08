import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { knowledgeGraphSchema, type KnowledgeGraph } from "./schema";

const fixturePath = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../../tests/fixtures/graph/valid-graph.json",
);

function loadFixture(): KnowledgeGraph {
  const parsed: unknown = JSON.parse(readFileSync(fixturePath, "utf8"));
  const result = knowledgeGraphSchema.safeParse(parsed);
  if (!result.success) {
    throw new Error(result.error.message);
  }
  return result.data;
}

describe("knowledgeGraphSchema", () => {
  it("parses the shared fixture", () => {
    const graph = loadFixture();
    expect(graph.nodes).toHaveLength(2);
    expect(graph.edges[0]?.relation).toBe("parent_of");
  });

  it("rejects an empty label", () => {
    const graph = loadFixture();
    const node = graph.nodes[0];
    expect(node).toBeDefined();
    const invalid = {
      ...graph,
      nodes: [{ ...node, label: "   " }, ...graph.nodes.slice(1)],
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });

  it("rejects React Flow fields on a node", () => {
    const graph = loadFixture();
    const node = graph.nodes[0];
    const invalid = {
      ...graph,
      nodes: [{ ...node, position: { x: 1, y: 2 } }, ...graph.nodes.slice(1)],
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });

  it("rejects a self-edge", () => {
    const graph = loadFixture();
    const edge = graph.edges[0];
    const invalid = {
      ...graph,
      edges: [{ ...edge, targetNodeId: edge?.sourceNodeId }],
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });

  it("rejects two hierarchy parents", () => {
    const graph = loadFixture();
    const extraId = "55555555-5555-4555-8555-555555555555";
    const edge = graph.edges[0];
    const node = graph.nodes[0];
    const invalid = {
      ...graph,
      nodes: [
        ...graph.nodes,
        {
          ...node,
          id: extraId,
          label: "Light",
        },
      ],
      edges: [
        ...graph.edges,
        {
          ...edge,
          id: "66666666-6666-4666-8666-666666666666",
          sourceNodeId: extraId,
        },
      ],
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });

  it("rejects a hierarchy cycle", () => {
    const graph = loadFixture();
    const edge = graph.edges[0];
    const invalid = {
      ...graph,
      edges: [
        ...graph.edges,
        {
          ...edge,
          id: "66666666-6666-4666-8666-666666666666",
          sourceNodeId: edge?.targetNodeId,
          targetNodeId: edge?.sourceNodeId,
          relation: "parent_of",
        },
      ],
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });

  it("rejects a mismatched project id", () => {
    const graph = loadFixture();
    const invalid = {
      ...graph,
      projectId: "77777777-7777-4777-8777-777777777777",
    };
    expect(knowledgeGraphSchema.safeParse(invalid).success).toBe(false);
  });
});
