import { describe, expect, it } from "vitest";
import { fixtureGraph } from "./fixture";
import {
  EMPTY_SELECTION,
  sameSelection,
  selectEdge,
  selectNode,
  selectionForGraph,
} from "./selection";

const PHOTO = "22222222-2222-4222-8222-222222222222";
const CHLORO = "33333333-3333-4333-8333-333333333333";
const EDGE = "44444444-4444-4444-8444-444444444444";

describe("graph selection", () => {
  it("replaces a node selection and toggles when extending", () => {
    const first = selectNode(EMPTY_SELECTION, PHOTO, false);
    expect(first).toEqual({ nodeIds: [PHOTO], edgeIds: [] });

    const both = selectNode(first, CHLORO, true);
    expect(both.nodeIds).toEqual([PHOTO, CHLORO]);

    const removed = selectNode(both, PHOTO, true);
    expect(removed).toEqual({ nodeIds: [CHLORO], edgeIds: [] });
    expect(sameSelection(first, { nodeIds: [PHOTO], edgeIds: [] })).toBe(true);
  });

  it("replaces an edge selection and can extend it with nodes", () => {
    const edge = selectEdge(EMPTY_SELECTION, EDGE, false);
    expect(edge).toEqual({ nodeIds: [], edgeIds: [EDGE] });

    const mixed = selectNode(edge, PHOTO, true);
    expect(mixed).toEqual({ nodeIds: [PHOTO], edgeIds: [EDGE] });

    const cleared = selectEdge(mixed, EDGE, true);
    expect(cleared).toEqual({ nodeIds: [PHOTO], edgeIds: [] });
  });

  it("drops missing ids and can clear edges for a mode change", () => {
    const selection = {
      nodeIds: [PHOTO, "missing-node"],
      edgeIds: [EDGE, "missing-edge"],
    };
    expect(selectionForGraph(fixtureGraph, selection, "keep")).toEqual({
      nodeIds: [PHOTO],
      edgeIds: [EDGE],
    });
    expect(selectionForGraph(fixtureGraph, selection, "clear")).toEqual({
      nodeIds: [PHOTO],
      edgeIds: [],
    });
    expect(fixtureGraph.nodes).toHaveLength(2);
  });
});
