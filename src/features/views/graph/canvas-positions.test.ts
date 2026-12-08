import { describe, expect, it } from "vitest";
import {
  emptyPositionMemory,
  rememberAutomaticLayout,
  resolveDisplayedPositions,
  type Point,
} from "./canvas-positions";

const MODE = "knowledge_graph" as const;
const PHOTO = "22222222-2222-4222-8222-222222222222";
const CHLORO = "33333333-3333-4333-8333-333333333333";

function node(id: string, x: number, y: number) {
  return { id, position: { x, y } };
}

function at(nodes: { id: string; position: Point }[], id: string): Point | undefined {
  return nodes.find((item) => item.id === id)?.position;
}

describe("canvas positions", () => {
  it("asks for automatic layout until every node is stored or remembered", () => {
    const stored = new Map<string, Point>([[PHOTO, { x: 0, y: 0 }]]);
    const result = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 0, 0), node(CHLORO, 0, 120)],
      stored,
      new Map(),
      emptyPositionMemory(),
    );
    expect(result.elk).toBe(true);
    expect(result.memory).toEqual(emptyPositionMemory());
  });

  it("keeps an automatic position until the stored layout changes", () => {
    const stored = new Map<string, Point>([[PHOTO, { x: 0, y: 0 }]]);
    const automatic = rememberAutomaticLayout(
      emptyPositionMemory(),
      MODE,
      [node(PHOTO, 10, 20), node(CHLORO, 30, 40)],
      stored,
    );
    const previous = new Map<string, Point>([
      [PHOTO, { x: 10, y: 20 }],
      [CHLORO, { x: 30, y: 40 }],
    ]);
    const held = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 0, 0), node(CHLORO, 0, 120)],
      stored,
      previous,
      automatic.memory,
    );
    expect(held.elk).toBe(false);
    expect(at(held.nodes, PHOTO)).toEqual({ x: 10, y: 20 });
    expect(at(held.nodes, CHLORO)).toEqual({ x: 30, y: 40 });

    const moved = new Map<string, Point>([
      [PHOTO, { x: 0, y: 0 }],
      [CHLORO, { x: 80, y: 90 }],
    ]);
    const dragged = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 0, 0), node(CHLORO, 0, 120)],
      moved,
      previous,
      held.memory,
    );
    expect(at(dragged.nodes, CHLORO)).toEqual({ x: 80, y: 90 });
    expect(at(dragged.nodes, PHOTO)).toEqual({ x: 10, y: 20 });

    const undone = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 0, 0), node(CHLORO, 0, 120)],
      stored,
      new Map([
        [PHOTO, { x: 10, y: 20 }],
        [CHLORO, { x: 80, y: 90 }],
      ]),
      dragged.memory,
    );
    expect(at(undone.nodes, CHLORO)).toEqual({ x: 30, y: 40 });
    expect(at(undone.nodes, PHOTO)).toEqual({ x: 10, y: 20 });
  });

  it("uses a stored drag after leaving the mode and does not share modes", () => {
    const stored = new Map<string, Point>([
      [PHOTO, { x: 0, y: 0 }],
      [CHLORO, { x: 80, y: 90 }],
    ]);
    const automatic = rememberAutomaticLayout(
      emptyPositionMemory(),
      MODE,
      [node(PHOTO, 10, 20), node(CHLORO, 30, 40)],
      new Map([[PHOTO, { x: 0, y: 0 }]]),
    );
    const dragged = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 0, 0), node(CHLORO, 0, 120)],
      stored,
      new Map([
        [PHOTO, { x: 10, y: 20 }],
        [CHLORO, { x: 30, y: 40 }],
      ]),
      automatic.memory,
    );
    const returned = resolveDisplayedPositions(
      MODE,
      [node(PHOTO, 1, 1), node(CHLORO, 2, 2)],
      stored,
      new Map(),
      dragged.memory,
    );
    expect(at(returned.nodes, PHOTO)).toEqual({ x: 10, y: 20 });
    expect(at(returned.nodes, CHLORO)).toEqual({ x: 80, y: 90 });

    const tree = resolveDisplayedPositions(
      "tree",
      [node(PHOTO, 4, 5), node(CHLORO, 6, 7)],
      new Map(),
      new Map(),
      returned.memory,
    );
    expect(tree.elk).toBe(true);
  });
});
