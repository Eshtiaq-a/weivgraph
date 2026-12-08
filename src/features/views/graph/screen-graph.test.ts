import { describe, expect, it } from "vitest";
import type { GraphFlowEdge, GraphFlowNode } from "@/lib/xyflow-adapter";
import { exportGraphImage } from "./image-export";
import { toScreenGraph } from "./screen-graph";

describe("on-screen graph capture", () => {
  it("keeps the drawn positions, labels, selection, and edge curve", () => {
    const nodes = [
      flowNode({
        id: "a",
        type: "concept",
        position: { x: 12, y: 24 },
        width: 180,
        selected: true,
        data: {
          label: "Photosynthesis",
          summary: "Converts light",
          kind: "concept",
          flow: "horizontal",
          links: [],
        },
      }),
      flowNode({
        id: "b",
        type: "card",
        position: { x: 400, y: 48 },
        data: {
          label: "Chlorophyll",
          summary: null,
          kind: "fact",
          flow: "horizontal",
          links: [{ id: "edge-1", text: "Child of Photosynthesis" }],
        },
      }),
    ];
    const edges = [
      flowEdge({
        id: "edge-1",
        source: "a",
        target: "b",
        type: "smoothstep",
        label: "parent",
        sourceHandle: "source-right",
        targetHandle: "target-left",
        selected: true,
      }),
    ];

    const screen = toScreenGraph("tree", nodes, edges);
    expect(screen.mode).toBe("tree");
    expect(screen.nodes[0]).toMatchObject({
      id: "a",
      x: 12,
      y: 24,
      width: 180,
      height: 108,
      label: "Photosynthesis",
      selected: true,
      variant: "concept",
    });
    expect(screen.nodes[1]).toMatchObject({
      id: "b",
      x: 400,
      y: 48,
      variant: "card",
      selected: false,
      links: [{ id: "edge-1", text: "Child of Photosynthesis" }],
    });
    expect(screen.edges[0]).toEqual({
      id: "edge-1",
      source: "a",
      target: "b",
      label: "parent",
      curve: "smoothstep",
      selected: true,
      sourceSide: "right",
      targetSide: "left",
    });

    const svg = new TextDecoder().decode(
      exportGraphImage(screen, {
        format: "svg",
        scope: "full",
        background: "transparent",
        padding: 20,
      }).bytes,
    );
    expect(svg).toContain("Photosynthesis");
    expect(svg).toContain("Chlorophyll");
    expect(svg).toContain('data-edge-id="edge-1"');
    expect(svg).toContain(">parent</text>");
    expect(svg).toContain(" L ");
  });
});

function flowNode(
  overrides: Partial<GraphFlowNode> & Pick<GraphFlowNode, "id">,
): GraphFlowNode {
  return {
    position: { x: 0, y: 0 },
    data: {
      label: overrides.id,
      summary: null,
      kind: "concept",
      flow: "vertical",
      links: [],
    },
    ...overrides,
  };
}

function flowEdge(
  overrides: Partial<GraphFlowEdge> & Pick<GraphFlowEdge, "id" | "source" | "target">,
): GraphFlowEdge {
  return {
    ...overrides,
  };
}
