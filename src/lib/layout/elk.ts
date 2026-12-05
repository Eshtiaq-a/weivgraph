import ELK, { type ElkNode } from "elkjs/lib/elk.bundled.js";
import type { LayoutRequest, LayoutResult } from "@/contracts";
import { layoutPositionSchema, type LayoutPosition } from "@/domain";
import { layoutChoiceForMode } from "./choice";

const SYNTHETIC_ROOT_ID = "__layout_root__";

const elk = new ELK();

type ElkEdge = {
  id: string;
  sources: string[];
  targets: string[];
};

/**
 * Runs the algorithm chosen for `request.mode`. Positions are a layout result,
 * not a write to the knowledge graph.
 */
export async function layoutWithElk(request: LayoutRequest): Promise<LayoutResult> {
  if (request.nodes.length === 0) {
    return { mode: request.mode, positions: [] };
  }

  const choice = layoutChoiceForMode(request.mode);
  let children: ElkNode[] = request.nodes.map((node) => ({
    id: node.id,
    width: node.width,
    height: node.height,
  }));
  let edges: ElkEdge[] = request.edges.map((edge) => ({
    id: edge.id,
    sources: [edge.source],
    targets: [edge.target],
  }));

  if (choice.algorithm === "radial") {
    const rooted = withSingleRadialRoot(children, edges);
    children = rooted.children;
    edges = rooted.edges;
  }

  const graph: ElkNode = {
    id: "root",
    layoutOptions: elkOptions(choice.algorithm, request.direction),
    children,
    edges: edges.length > 0 ? edges : undefined,
  };

  const laidOut = await elk.layout(graph);
  const byId = new Map(request.nodes.map((node) => [node.id, node]));
  const positions: LayoutPosition[] = [];

  for (const child of laidOut.children ?? []) {
    if (!child.id || child.id === SYNTHETIC_ROOT_ID) {
      continue;
    }
    const input = byId.get(child.id);
    if (!input || child.x === undefined || child.y === undefined) {
      continue;
    }
    positions.push(
      layoutPositionSchema.parse({
        nodeId: child.id,
        viewMode: request.mode,
        x: child.x,
        y: child.y,
        width: input.width,
        height: input.height,
      }),
    );
  }

  if (positions.length !== request.nodes.length) {
    throw new Error(
      `ELK returned ${positions.length} positions for ${request.nodes.length} nodes`,
    );
  }

  if (choice.algorithm === "radial") {
    separateRadialNodes(positions, 72);
  }

  return { mode: request.mode, positions };
}

/**
 * Radial ELK keeps only a sliver between node boxes, which hides the edge label.
 * Push pairs apart until one axis has a clear gap. Coordinates stay on the view.
 */
function separateRadialNodes(positions: LayoutPosition[], minGap: number): void {
  const boxes = positions.map((position) => ({
    position,
    x: position.x,
    y: position.y,
    width: position.width ?? 1,
    height: position.height ?? 1,
  }));

  for (let pass = 0; pass < 16; pass += 1) {
    let moved = false;
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        const a = boxes[i];
        const b = boxes[j];
        if (!a || !b) {
          continue;
        }
        const gapX = axisGap(a.x, a.width, b.x, b.width);
        const gapY = axisGap(a.y, a.height, b.y, b.height);
        if (gapX >= minGap || gapY >= minGap) {
          continue;
        }
        moved = true;
        const alongX = gapX >= gapY;
        const half = (minGap - (alongX ? gapX : gapY)) / 2;
        if (alongX) {
          if (a.x <= b.x) {
            a.x -= half;
            b.x += half;
          } else {
            a.x += half;
            b.x -= half;
          }
        } else if (a.y <= b.y) {
          a.y -= half;
          b.y += half;
        } else {
          a.y += half;
          b.y -= half;
        }
      }
    }
    if (!moved) {
      break;
    }
  }

  for (const box of boxes) {
    box.position.x = box.x;
    box.position.y = box.y;
  }
}

function axisGap(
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

function elkOptions(
  algorithm: ReturnType<typeof layoutChoiceForMode>["algorithm"],
  direction: LayoutRequest["direction"],
): Record<string, string> {
  const options: Record<string, string> = {
    "elk.algorithm": algorithm,
    "elk.spacing.nodeNode": "40",
    "elk.padding": "[top=16,left=16,bottom=16,right=16]",
  };

  if (algorithm === "layered") {
    options["elk.direction"] = direction === "RADIAL" ? "RIGHT" : direction;
    options["elk.layered.spacing.nodeNodeBetweenLayers"] = "80";
  } else if (algorithm === "mrtree") {
    options["elk.direction"] = direction === "RADIAL" ? "DOWN" : direction;
  } else if (algorithm === "radial") {
    options["elk.radial.centerOnRoot"] = "true";
  }

  return options;
}

/** Radial ELK wants one root. Extra roots hang off a node that is not rendered. */
function withSingleRadialRoot(
  children: ElkNode[],
  edges: ElkEdge[],
): { children: ElkNode[]; edges: ElkEdge[] } {
  const targeted = new Set(edges.flatMap((edge) => edge.targets));
  const roots = children.filter((child) => !targeted.has(child.id));
  if (roots.length <= 1) {
    return { children, edges };
  }

  return {
    children: [...children, { id: SYNTHETIC_ROOT_ID, width: 8, height: 8 }],
    edges: [
      ...edges,
      ...roots.map((root, index) => ({
        id: `${SYNTHETIC_ROOT_ID}-${index}`,
        sources: [SYNTHETIC_ROOT_ID],
        targets: [root.id],
      })),
    ],
  };
}
