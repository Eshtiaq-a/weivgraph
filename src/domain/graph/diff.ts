import type { ConceptNode, GraphPatch, GraphPatchOp, KnowledgeGraph, LayoutPosition, RelationEdge } from "./schema";
import { LIMITS } from "@/domain/limits";

/**
 * Compute the wire patches that turn `prev` into `next`.
 * Used by the persistence sync: the editor keeps an in-memory history and the
 * host receives the minimal set of ops. Ops are ordered so every intermediate
 * state is valid (deletes first, then nodes, then edges, then layouts) and split
 * into chunks of at most `LIMITS.maxPatchOps`.
 */
export function diffGraphOps(prev: KnowledgeGraph, next: KnowledgeGraph): GraphPatchOp[] {
  const prevNodes = new Map(prev.nodes.map((n) => [n.id, n]));
  const nextNodes = new Map(next.nodes.map((n) => [n.id, n]));
  const prevEdges = new Map(prev.edges.map((e) => [e.id, e]));
  const nextEdges = new Map(next.edges.map((e) => [e.id, e]));

  const deleteEdges: GraphPatchOp[] = [];
  const deleteNodes: GraphPatchOp[] = [];
  const deleteLayouts: GraphPatchOp[] = [];
  const createNodes: GraphPatchOp[] = [];
  const updateNodes: GraphPatchOp[] = [];
  const createEdges: GraphPatchOp[] = [];
  const updateEdgesDemote: GraphPatchOp[] = [];
  const updateEdges: GraphPatchOp[] = [];
  const setLayouts: GraphPatchOp[] = [];

  for (const [id, edge] of prevEdges) {
    const after = nextEdges.get(id);
    if (!after || !sameEdgeIdentity(edge, after)) {
      // Host removes edges of deleted nodes itself; only send explicit deletes
      // for edges whose endpoints survive.
      if (nextNodes.has(edge.sourceNodeId) && nextNodes.has(edge.targetNodeId)) {
        deleteEdges.push({ op: "delete_edge", edgeId: id });
      } else if (after) {
        deleteEdges.push({ op: "delete_edge", edgeId: id });
      }
    }
  }

  for (const id of prevNodes.keys()) {
    if (!nextNodes.has(id)) {
      deleteNodes.push({ op: "delete_node", nodeId: id });
    }
  }

  for (const [id, node] of nextNodes) {
    const before = prevNodes.get(id);
    if (!before) {
      createNodes.push({ op: "create_node", node });
      continue;
    }
    const patch = nodeChanges(before, node);
    if (patch) {
      updateNodes.push({ op: "update_node", nodeId: id, patch });
    }
  }

  for (const [id, edge] of nextEdges) {
    const before = prevEdges.get(id);
    if (!before || !sameEdgeIdentity(before, edge)) {
      createEdges.push({ op: "create_edge", edge });
      continue;
    }
    const patch = edgeChanges(before, edge);
    if (patch) {
      // Moving an edge away from `parent_of` first keeps the one-parent rule
      // valid while another edge becomes `parent_of` in the same patch.
      const target = before.relation === "parent_of" && edge.relation !== "parent_of" ? updateEdgesDemote : updateEdges;
      target.push({ op: "update_edge", edgeId: id, patch });
    }
  }

  const layoutKey = (l: LayoutPosition) => `${l.nodeId}\0${l.viewMode}`;
  const prevLayouts = new Map(prev.layouts.map((l) => [layoutKey(l), l]));
  const nextLayouts = new Map(next.layouts.map((l) => [layoutKey(l), l]));
  for (const [key, layout] of prevLayouts) {
    if (!nextLayouts.has(key) && nextNodes.has(layout.nodeId)) {
      deleteLayouts.push({ op: "delete_layout", nodeId: layout.nodeId, viewMode: layout.viewMode });
    }
  }
  for (const [key, layout] of nextLayouts) {
    const before = prevLayouts.get(key);
    if (!before || !sameLayout(before, layout)) {
      setLayouts.push({ op: "set_layout", layout });
    }
  }

  return [
    ...deleteEdges,
    ...deleteLayouts,
    ...deleteNodes,
    ...createNodes,
    ...updateNodes,
    ...updateEdgesDemote,
    ...updateEdges,
    ...createEdges,
    ...setLayouts,
  ];
}

export function diffGraphPatches(
  prev: KnowledgeGraph,
  next: KnowledgeGraph,
  baseRevision: number,
): Omit<GraphPatch, "baseRevision">[] & { baseRevision?: number }[] {
  const ops = diffGraphOps(prev, next);
  const chunks: { projectId: string; ops: GraphPatchOp[]; baseRevision?: number }[] = [];
  for (let i = 0; i < ops.length; i += LIMITS.maxPatchOps) {
    chunks.push({ projectId: next.projectId, ops: ops.slice(i, i + LIMITS.maxPatchOps) });
  }
  if (chunks[0]) {
    chunks[0].baseRevision = baseRevision;
  }
  return chunks;
}

function sameEdgeIdentity(a: RelationEdge, b: RelationEdge): boolean {
  return a.sourceNodeId === b.sourceNodeId && a.targetNodeId === b.targetNodeId;
}

function nodeChanges(a: ConceptNode, b: ConceptNode) {
  const patch: { label?: string; summary?: string | null; kind?: ConceptNode["kind"]; props?: Record<string, unknown> } = {};
  if (a.label !== b.label) patch.label = b.label;
  if ((a.summary ?? null) !== (b.summary ?? null)) patch.summary = b.summary ?? null;
  if (a.kind !== b.kind) patch.kind = b.kind;
  if (!sameJson(a.props, b.props)) patch.props = b.props;
  return Object.keys(patch).length > 0 ? patch : null;
}

function edgeChanges(a: RelationEdge, b: RelationEdge) {
  const patch: { relation?: RelationEdge["relation"]; label?: string | null; weight?: number | null; props?: Record<string, unknown> } = {};
  if (a.relation !== b.relation) patch.relation = b.relation;
  if ((a.label ?? null) !== (b.label ?? null)) patch.label = b.label ?? null;
  if ((a.weight ?? null) !== (b.weight ?? null)) patch.weight = b.weight ?? null;
  if (!sameJson(a.props, b.props)) patch.props = b.props;
  return Object.keys(patch).length > 0 ? patch : null;
}

function sameLayout(a: LayoutPosition, b: LayoutPosition): boolean {
  return a.x === b.x && a.y === b.y && (a.width ?? null) === (b.width ?? null) && (a.height ?? null) === (b.height ?? null);
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a ?? {}) === JSON.stringify(b ?? {});
}
