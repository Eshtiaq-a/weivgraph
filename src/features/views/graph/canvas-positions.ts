import type { ViewMode } from "@/domain";

export type Point = {
  x: number;
  y: number;
};

/**
 * View memory for positions the graph has not stored yet.
 * Automatic layout fills gaps. A stored layout wins once it changes.
 * This is not a second graph: labels, edges, and committed coordinates stay on KnowledgeGraph.
 */
export type PositionMemory = {
  placed: ReadonlyMap<string, Point>;
  baseline: ReadonlyMap<string, string>;
  origin: ReadonlyMap<string, "auto" | "stored">;
};

type PlacedNode = {
  id: string;
  position: Point;
};

export function emptyPositionMemory(): PositionMemory {
  return {
    placed: new Map(),
    baseline: new Map(),
    origin: new Map(),
  };
}

export function positionKey(mode: ViewMode, nodeId: string): string {
  return `${mode}\0${nodeId}`;
}

export function layoutSignature(point: Point | null): string {
  if (!point) {
    return "";
  }
  return `${point.x}\0${point.y}`;
}

export function resolveDisplayedPositions<T extends PlacedNode>(
  mode: ViewMode,
  nodes: readonly T[],
  stored: ReadonlyMap<string, Point>,
  previous: ReadonlyMap<string, Point>,
  memory: PositionMemory,
): { nodes: T[]; elk: boolean; memory: PositionMemory } {
  const needsLayout = nodes.some((node) => {
    const key = positionKey(mode, node.id);
    return !memory.placed.has(key) && !stored.has(node.id);
  });
  if (needsLayout) {
    return { nodes: nodes.map((node) => ({ ...node })), elk: true, memory };
  }

  const placed = new Map(memory.placed);
  const baseline = new Map(memory.baseline);
  const origin = new Map(memory.origin);
  const resolved = nodes.map((node) => {
    const key = positionKey(mode, node.id);
    const storedPoint = stored.get(node.id) ?? null;
    const signature = layoutSignature(storedPoint);
    const known = baseline.has(key);
    const changed = known && baseline.get(key) !== signature;
    const automatic = placed.get(key);
    let position = node.position;
    let nextOrigin = origin.get(key) ?? "auto";

    if (!known || changed) {
      if (storedPoint) {
        position = storedPoint;
        nextOrigin = "stored";
      } else if (automatic) {
        position = automatic;
        nextOrigin = "auto";
      } else {
        nextOrigin = "auto";
      }
      baseline.set(key, signature);
      origin.set(key, nextOrigin);
    } else if (nextOrigin === "stored" && storedPoint) {
      position = storedPoint;
    } else if (previous.has(node.id)) {
      const live = previous.get(node.id);
      if (live) {
        position = live;
      }
    } else if (automatic) {
      position = automatic;
    } else if (storedPoint) {
      position = storedPoint;
    }

    return { ...node, position: { x: position.x, y: position.y } };
  });

  return {
    nodes: resolved,
    elk: false,
    memory: { placed, baseline, origin },
  };
}

/** Record an automatic layout. Stored origins stay put so a later layout does not hide a drag. */
export function rememberAutomaticLayout<T extends PlacedNode>(
  memory: PositionMemory,
  mode: ViewMode,
  nodes: readonly T[],
  stored: ReadonlyMap<string, Point>,
): { nodes: T[]; memory: PositionMemory } {
  const placed = new Map(memory.placed);
  const baseline = new Map(memory.baseline);
  const origin = new Map(memory.origin);
  const displayed = nodes.map((node) => {
    const key = positionKey(mode, node.id);
    const storedPoint = stored.get(node.id) ?? null;
    if (origin.get(key) === "stored" && storedPoint) {
      placed.set(key, { x: storedPoint.x, y: storedPoint.y });
      return { ...node, position: { x: storedPoint.x, y: storedPoint.y } };
    }
    const position = { x: node.position.x, y: node.position.y };
    placed.set(key, position);
    baseline.set(key, layoutSignature(storedPoint));
    origin.set(key, "auto");
    return { ...node, position };
  });
  return { nodes: displayed, memory: { placed, baseline, origin } };
}
