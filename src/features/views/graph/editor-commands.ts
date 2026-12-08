import type { EditorSelection } from "@/contracts";
import { WeivGraphError } from "@/contracts/errors";
import {
  LIMITS,
  type KnowledgeGraph,
  type NodeKind,
  type RelationKind,
  type ViewMode,
} from "@/domain";
import {
  HIERARCHY_RELATION,
  type ConceptNode,
  type GraphPatchOp,
  type RelationEdge,
} from "@/domain/graph/schema";
import {
  addNode,
  commit,
  connect,
  duplicate,
  updateEdge,
  updateNode,
  type GraphHistory,
} from "@/domain/graph/apply";
import { nodeSizeForMode } from "@/lib/layout/metrics";

const CHILD_GAP = 48;
const MOVE_EPSILON = 0.5;

export type EditorPoint = {
  x: number;
  y: number;
};

export type NodeMove = {
  nodeId: string;
  x: number;
  y: number;
};

export function renameNode(
  history: GraphHistory,
  nodeId: string,
  label: string,
): GraphHistory {
  const next = requiredText(label, "Name is required", LIMITS.nodeLabelMax);
  const node = findNode(history.graph, nodeId);
  if (node.label === next) {
    return history;
  }
  return updateNode(history, nodeId, { label: next });
}

export function describeNode(
  history: GraphHistory,
  nodeId: string,
  description: string,
): GraphHistory {
  const summary = optionalText(description, LIMITS.nodeSummaryMax);
  const node = findNode(history.graph, nodeId);
  if ((node.summary ?? null) === summary) {
    return history;
  }
  return updateNode(history, nodeId, { summary });
}

export function changeNodeKind(
  history: GraphHistory,
  nodeId: string,
  kind: NodeKind,
): GraphHistory {
  const node = findNode(history.graph, nodeId);
  if (node.kind === kind) {
    return history;
  }
  return updateNode(history, nodeId, { kind });
}

export function createStandaloneNode(
  history: GraphHistory,
  input: {
    id: string;
    now: string;
    mode: ViewMode;
    position?: EditorPoint;
    label?: string;
    kind?: NodeKind;
  },
): GraphHistory {
  const requested = input.label?.trim() ?? "";
  const label =
    requested.length > 0
      ? requiredText(requested, "Name is required", LIMITS.nodeLabelMax)
      : "New concept";
  const node: ConceptNode = {
    id: input.id,
    projectId: history.graph.projectId,
    label,
    summary: null,
    kind: input.kind ?? "concept",
    props: {},
    sourceIds: [],
    origin: "user",
    createdAt: input.now,
    updatedAt: input.now,
  };
  const ops: GraphPatchOp[] = [{ op: "create_node", node }];
  if (input.position) {
    ops.push({
      op: "set_layout",
      layout: {
        nodeId: input.id,
        viewMode: input.mode,
        x: input.position.x,
        y: input.position.y,
        width: null,
        height: null,
      },
    });
  }
  return commit(history, {
    projectId: history.graph.projectId,
    baseRevision: history.graph.revision,
    ops,
  });
}

/** Clear manual positions for `mode` so ELK recomputes a fresh layout in one undoable step. */
export function resetModeLayouts(history: GraphHistory, mode: ViewMode): GraphHistory {
  const ops: GraphPatchOp[] = history.graph.layouts
    .filter((layout) => layout.viewMode === mode)
    .map((layout) => ({
      op: "delete_layout" as const,
      nodeId: layout.nodeId,
      viewMode: mode,
    }));
  if (ops.length === 0) {
    return history;
  }
  return commit(history, {
    projectId: history.graph.projectId,
    baseRevision: history.graph.revision,
    ops,
  });
}

export function labelEdge(
  history: GraphHistory,
  edgeId: string,
  label: string,
): GraphHistory {
  const next = optionalText(label, LIMITS.edgeLabelMax);
  const edge = findEdge(history.graph, edgeId);
  if ((edge.label ?? null) === next) {
    return history;
  }
  return updateEdge(history, edgeId, { label: next });
}

export function relateEdge(
  history: GraphHistory,
  edgeId: string,
  relation: RelationKind,
): GraphHistory {
  const edge = findEdge(history.graph, edgeId);
  if (edge.relation === relation) {
    return history;
  }
  return updateEdge(history, edgeId, { relation });
}

export function defaultRelation(
  mode: ViewMode,
  graph: KnowledgeGraph,
  targetNodeId: string,
): RelationKind {
  if (mode !== "mind_map" && mode !== "tree") {
    return "related_to";
  }
  const hasParent = graph.edges.some(
    (edge) => edge.relation === HIERARCHY_RELATION && edge.targetNodeId === targetNodeId,
  );
  return hasParent ? "related_to" : HIERARCHY_RELATION;
}

export function createEdge(
  history: GraphHistory,
  input: {
    id: string;
    sourceNodeId: string;
    targetNodeId: string;
    relation: RelationKind;
    now: string;
    label?: string | null;
  },
): GraphHistory {
  return connect(history, {
    id: input.id,
    sourceNodeId: input.sourceNodeId,
    targetNodeId: input.targetNodeId,
    relation: input.relation,
    label: input.label ?? null,
    origin: "user",
    createdAt: input.now,
    updatedAt: input.now,
  });
}

/**
 * One undo step: the child, its parent link, and a layout beside the parent.
 * `addNode` and `connect` build the records; `commit` stores them together.
 */
export function addChild(
  history: GraphHistory,
  input: {
    parentId: string;
    childId: string;
    edgeId: string;
    now: string;
    mode: ViewMode;
    parentPosition: EditorPoint;
    label?: string;
  },
): GraphHistory {
  findNode(history.graph, input.parentId);
  const requested = input.label?.trim() ?? "";
  const label =
    requested.length > 0
      ? requiredText(requested, "Name is required", LIMITS.nodeLabelMax)
      : "New concept";
  const node: ConceptNode = {
    id: input.childId,
    projectId: history.graph.projectId,
    label,
    summary: null,
    kind: "concept",
    props: {},
    sourceIds: [],
    origin: "user",
    createdAt: input.now,
    updatedAt: input.now,
  };
  const produced = connect(addNode(history.graph, node), {
    id: input.edgeId,
    sourceNodeId: input.parentId,
    targetNodeId: input.childId,
    relation: HIERARCHY_RELATION,
    origin: "user",
    createdAt: input.now,
    updatedAt: input.now,
  });
  const size = nodeSizeForMode(input.mode);
  const below = input.mode === "tree" || input.mode === "concept_cards";
  return commitAdded(history, produced, [
    {
      op: "set_layout",
      layout: {
        nodeId: input.childId,
        viewMode: input.mode,
        x: input.parentPosition.x + (below ? 0 : size.width + CHILD_GAP),
        y: input.parentPosition.y + (below ? size.height + CHILD_GAP : 0),
        width: null,
        height: null,
      },
    },
  ]);
}

export function duplicateSelection(
  history: GraphHistory,
  input: {
    nodeIds: readonly string[];
    nextId: () => string;
    now: string;
    mode: ViewMode;
    positions: Readonly<Record<string, EditorPoint | undefined>>;
  },
): { history: GraphHistory; nodeIds: string[] } {
  const produced = duplicate(history.graph, {
    nodeIds: input.nodeIds,
    nextId: input.nextId,
    now: input.now,
  });
  const created = produced.nodes.filter(
    (node) => !history.graph.nodes.some((current) => current.id === node.id),
  );
  const overrides = copyLayouts(
    input.nodeIds,
    created.map((node) => node.id),
    input.mode,
    input.positions,
    produced,
  );
  return {
    history: commitAdded(history, produced, overrides),
    nodeIds: created.map((node) => node.id),
  };
}

export function moveNodes(
  history: GraphHistory,
  mode: ViewMode,
  moves: readonly NodeMove[],
): GraphHistory {
  const ops: GraphPatchOp[] = [];
  const seen = new Set<string>();
  for (const move of moves) {
    if (seen.has(move.nodeId)) {
      continue;
    }
    seen.add(move.nodeId);
    if (!Number.isFinite(move.x) || !Number.isFinite(move.y)) {
      invalid("Position must be a finite number");
    }
    findNode(history.graph, move.nodeId);
    const existing = history.graph.layouts.find(
      (layout) => layout.nodeId === move.nodeId && layout.viewMode === mode,
    );
    if (
      existing &&
      Math.abs(existing.x - move.x) <= MOVE_EPSILON &&
      Math.abs(existing.y - move.y) <= MOVE_EPSILON
    ) {
      continue;
    }
    ops.push({
      op: "set_layout",
      layout: {
        nodeId: move.nodeId,
        viewMode: mode,
        x: move.x,
        y: move.y,
        width: existing?.width ?? null,
        height: existing?.height ?? null,
      },
    });
  }
  if (ops.length === 0) {
    return history;
  }
  return commit(history, {
    projectId: history.graph.projectId,
    baseRevision: history.graph.revision,
    ops,
  });
}

/** One undo step. Incident links and layouts are removed with each node. */
export function deleteSelection(
  history: GraphHistory,
  selection: EditorSelection,
): GraphHistory {
  const nodeIds = existingUnique(
    selection.nodeIds,
    new Set(history.graph.nodes.map((node) => node.id)),
  );
  const nodeSet = new Set(nodeIds);
  const ops: GraphPatchOp[] = [];
  const seenEdges = new Set<string>();
  for (const edge of history.graph.edges) {
    const selected = selection.edgeIds.includes(edge.id);
    const incident = nodeSet.has(edge.sourceNodeId) || nodeSet.has(edge.targetNodeId);
    if ((selected || incident) && !seenEdges.has(edge.id)) {
      seenEdges.add(edge.id);
      ops.push({ op: "delete_edge", edgeId: edge.id });
    }
  }
  for (const nodeId of nodeIds) {
    for (const layout of history.graph.layouts) {
      if (layout.nodeId === nodeId) {
        ops.push({ op: "delete_layout", nodeId, viewMode: layout.viewMode });
      }
    }
  }
  for (const nodeId of nodeIds) {
    ops.push({ op: "delete_node", nodeId });
  }
  if (ops.length === 0) {
    invalid("Select a node or a link to delete");
  }
  return commit(history, {
    projectId: history.graph.projectId,
    baseRevision: history.graph.revision,
    ops,
  });
}

export function deleteConfirmation(
  graph: KnowledgeGraph,
  selection: EditorSelection,
): string {
  const nodes = selection.nodeIds
    .map((id) => graph.nodes.find((node) => node.id === id)?.label)
    .filter((label): label is string => Boolean(label));
  const nodeIds = new Set(
    selection.nodeIds.filter((id) => graph.nodes.some((node) => node.id === id)),
  );
  const edges = selection.edgeIds.filter((id) => {
    const edge = graph.edges.find((item) => item.id === id);
    if (!edge) {
      return false;
    }
    return !nodeIds.has(edge.sourceNodeId) && !nodeIds.has(edge.targetNodeId);
  });
  if (nodes.length === 0 && edges.length === 0) {
    return "Select a node or a link to delete.";
  }
  if (nodes.length === 1 && edges.length === 0) {
    return `Delete ${nodes[0]}? Links to and from it are removed. Undo can restore them.`;
  }
  if (nodes.length === 0 && edges.length === 1) {
    const edge = graph.edges.find((item) => item.id === edges[0]);
    const source =
      graph.nodes.find((node) => node.id === edge?.sourceNodeId)?.label ?? "Unknown";
    const target =
      graph.nodes.find((node) => node.id === edge?.targetNodeId)?.label ?? "Unknown";
    return `Delete the link from ${source} to ${target}? Undo can restore it.`;
  }
  if (nodes.length > 1 && edges.length === 0) {
    return `Delete ${nodes.length} nodes? Their links are removed. Undo can restore them.`;
  }
  if (nodes.length === 0 && edges.length > 1) {
    return `Delete ${edges.length} links? Undo can restore them.`;
  }
  return `Delete ${nodes.length} nodes and ${edges.length} links? Undo can restore them.`;
}

function commitAdded(
  history: GraphHistory,
  produced: KnowledgeGraph,
  extra: readonly GraphPatchOp[],
): GraphHistory {
  const ops = mergeLayoutOps(addedOps(history.graph, produced), extra);
  if (ops.length === 0) {
    return history;
  }
  return commit(history, {
    projectId: history.graph.projectId,
    baseRevision: history.graph.revision,
    ops,
  });
}

function addedOps(before: KnowledgeGraph, after: KnowledgeGraph): GraphPatchOp[] {
  const nodeIds = new Set(before.nodes.map((node) => node.id));
  const edgeIds = new Set(before.edges.map((edge) => edge.id));
  const layouts = new Set(
    before.layouts.map((layout) => layoutKey(layout.nodeId, layout.viewMode)),
  );
  const ops: GraphPatchOp[] = [];
  for (const node of after.nodes) {
    if (!nodeIds.has(node.id)) {
      ops.push({ op: "create_node", node });
    }
  }
  for (const edge of after.edges) {
    if (!edgeIds.has(edge.id)) {
      ops.push({ op: "create_edge", edge });
    }
  }
  for (const layout of after.layouts) {
    if (!layouts.has(layoutKey(layout.nodeId, layout.viewMode))) {
      ops.push({ op: "set_layout", layout });
    }
  }
  return ops;
}

function mergeLayoutOps(
  base: readonly GraphPatchOp[],
  extra: readonly GraphPatchOp[],
): GraphPatchOp[] {
  const overrideKeys = new Set(
    extra.flatMap((op) =>
      op.op === "set_layout" ? [layoutKey(op.layout.nodeId, op.layout.viewMode)] : [],
    ),
  );
  const kept = base.filter((op) => {
    if (op.op !== "set_layout") {
      return true;
    }
    return !overrideKeys.has(layoutKey(op.layout.nodeId, op.layout.viewMode));
  });
  return [...kept, ...extra];
}

function copyLayouts(
  sourceIds: readonly string[],
  createdIds: readonly string[],
  mode: ViewMode,
  positions: Readonly<Record<string, EditorPoint | undefined>>,
  produced: KnowledgeGraph,
): GraphPatchOp[] {
  const ops: GraphPatchOp[] = [];
  for (let index = 0; index < sourceIds.length; index += 1) {
    const sourceId = sourceIds[index];
    const copyId = createdIds[index];
    if (!sourceId || !copyId) {
      continue;
    }
    const point = positions[sourceId];
    if (!point || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
      continue;
    }
    const existing = produced.layouts.find(
      (layout) => layout.nodeId === copyId && layout.viewMode === mode,
    );
    const offset = copyOffset(mode);
    ops.push({
      op: "set_layout",
      layout: {
        nodeId: copyId,
        viewMode: mode,
        x: point.x + offset.x,
        y: point.y + offset.y,
        width: existing?.width ?? null,
        height: existing?.height ?? null,
      },
    });
  }
  return ops;
}

/** Step past the source in both axes so the copy misses a neighbour beside or below it. */
function copyOffset(mode: ViewMode): EditorPoint {
  const size = nodeSizeForMode(mode);
  return {
    x: size.width + CHILD_GAP,
    y: size.height + CHILD_GAP,
  };
}

function layoutKey(nodeId: string, mode: ViewMode): string {
  return `${nodeId}\0${mode}`;
}

function existingUnique(ids: readonly string[], known: ReadonlySet<string>): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const id of ids) {
    if (!known.has(id) || seen.has(id)) {
      continue;
    }
    seen.add(id);
    result.push(id);
  }
  return result;
}

function findNode(graph: KnowledgeGraph, nodeId: string): ConceptNode {
  const node = graph.nodes.find((item) => item.id === nodeId);
  if (!node) {
    missing(`Node ${nodeId} was not found`, nodeId);
  }
  return node;
}

function findEdge(graph: KnowledgeGraph, edgeId: string): RelationEdge {
  const edge = graph.edges.find((item) => item.id === edgeId);
  if (!edge) {
    missing(`Edge ${edgeId} was not found`, edgeId);
  }
  return edge;
}

function requiredText(value: string, emptyMessage: string, max: number): string {
  const trimmed = value.trim();
  if (trimmed.length === 0) {
    invalid(emptyMessage);
  }
  if (trimmed.length > max) {
    invalid(`Use at most ${max} characters`);
  }
  return trimmed;
}

function optionalText(value: string, max: number): string | null {
  const trimmed = value.trim();
  if (trimmed.length > max) {
    invalid(`Use at most ${max} characters`);
  }
  return trimmed.length === 0 ? null : trimmed;
}

function invalid(message: string): never {
  throw new WeivGraphError({ code: "validation", message, details: null });
}

function missing(message: string, id: string): never {
  throw new WeivGraphError({ code: "not_found", message, details: { id } });
}
