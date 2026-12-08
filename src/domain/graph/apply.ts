import { z } from "zod";
import type { AppErrorCode } from "@/contracts/errors";
import { WeivGraphError } from "@/contracts/errors";
import { LIMITS } from "@/domain/limits";
import {
  HIERARCHY_RELATION,
  graphPatchOpSchema,
  graphPatchSchema,
  knowledgeGraphSchema,
  nodeKindSchema,
  originSchema,
  relationKindSchema,
  type ConceptNode,
  type GraphPatch,
  type GraphPatchOp,
  type KnowledgeGraph,
  type LayoutPosition,
  type NodeKind,
  type Origin,
  type RelationEdge,
  type RelationKind,
} from "./schema";

/**
 * Renderer-independent graph edits.
 * Patches use the GraphPatch contract. This module does not import React,
 * React Flow / XYFlow, ELK, or Tauri. Views adapt KnowledgeGraph elsewhere.
 *
 * Low-level patch ops do not cascade: deleting a node that still has edges
 * fails validation. `removeNode` deletes incident edges and layouts first.
 * Update ops cannot carry timestamps; `updatedAt` changes only when a create
 * payload includes it.
 */

export type NodePatch = Extract<GraphPatchOp, { op: "update_node" }>["patch"];
export type EdgePatch = Extract<GraphPatchOp, { op: "update_edge" }>["patch"];

const DUPLICATE_LAYOUT_OFFSET = 32;

export type ConnectInput = {
  id: string;
  sourceNodeId: string;
  targetNodeId: string;
  relation: RelationKind;
  label?: string | null;
  weight?: number | null;
  props?: Record<string, unknown>;
  sourceIds?: string[];
  origin?: Origin;
  createdAt: string;
  updatedAt: string;
};

export type DisconnectInput = {
  sourceNodeId: string;
  targetNodeId: string;
  /** When omitted, every relation from source to target is removed. */
  relation?: RelationKind;
};

export type DuplicateInput = {
  /** Nodes to copy. New ids are drawn in this order. */
  nodeIds: readonly string[];
  /** Called once per copied node, then once per copied internal edge. */
  nextId: () => string;
  /** Timestamp for createdAt and updatedAt on copies. */
  now: string;
  /** Appended to labels. Defaults to " copy". */
  labelSuffix?: string;
};

export type GroupInput = {
  nodeIds: readonly string[];
  /** New parent node. Its id is the group id. */
  group: ConceptNode;
  /**
   * Called once for the adopting parent edge when the wrap stays in the tree,
   * then once per selection root (group → root).
   */
  nextId: () => string;
};

export type UngroupInput = {
  nodeId: string;
  /** Called once per direct child when the group has a parent. */
  nextId: () => string;
  now: string;
};

export type SearchHit =
  | { readonly match: "node"; readonly node: ConceptNode }
  | { readonly match: "edge"; readonly edge: RelationEdge };

export type GraphFilter = {
  /** Case-insensitive match on node label, summary, and kind. */
  text?: string;
  kinds?: readonly NodeKind[];
  relations?: readonly RelationKind[];
  origins?: readonly Origin[];
};

type HistoryEntry = {
  readonly forwardOps: readonly GraphPatchOp[];
  readonly inverseOps: readonly GraphPatchOp[];
};

/**
 * In-memory undo stack. It is not persisted.
 * Revision only increases: undo and redo restore nodes, edges, and layouts
 * and then set revision to the current revision plus one.
 */
export type GraphHistory = {
  readonly graph: KnowledgeGraph;
  readonly past: readonly HistoryEntry[];
  readonly future: readonly HistoryEntry[];
};

type Draft = {
  nodes: ConceptNode[];
  edges: RelationEdge[];
  layouts: LayoutPosition[];
};

function fail(
  code: AppErrorCode,
  message: string,
  details: Record<string, unknown> | null = null,
): never {
  throw new WeivGraphError({
    code,
    message: message.slice(0, 2_000),
    details,
  });
}

function issueMessage(error: z.ZodError): string {
  return error.issues[0]?.message ?? "Invalid value";
}

function isHistory(value: KnowledgeGraph | GraphHistory): value is GraphHistory {
  return "past" in value && "future" in value && "graph" in value;
}

function parseGraph(graph: KnowledgeGraph): KnowledgeGraph {
  const parsed = knowledgeGraphSchema.safeParse(graph);
  if (!parsed.success) {
    fail("validation", issueMessage(parsed.error));
  }
  return parsed.data;
}

function parsePatch(patch: unknown): GraphPatch {
  const parsed = graphPatchSchema.safeParse(patch);
  if (!parsed.success) {
    fail("validation", issueMessage(parsed.error));
  }
  return parsed.data;
}

function parseOps(ops: readonly GraphPatchOp[]): GraphPatchOp[] {
  if (ops.length === 0) {
    fail("validation", "Graph edit has no operations");
  }
  return ops.map((op) => {
    const parsed = graphPatchOpSchema.safeParse(op);
    if (!parsed.success) {
      fail("validation", issueMessage(parsed.error));
    }
    return parsed.data;
  });
}

function cloneNode(node: ConceptNode): ConceptNode {
  return structuredClone(node);
}

function cloneEdge(edge: RelationEdge): RelationEdge {
  return structuredClone(edge);
}

function applyNodePatch(node: ConceptNode, patch: NodePatch): ConceptNode {
  return {
    ...node,
    ...(patch.label !== undefined ? { label: patch.label } : {}),
    ...(patch.summary !== undefined ? { summary: patch.summary } : {}),
    ...(patch.kind !== undefined ? { kind: patch.kind } : {}),
    ...(patch.props !== undefined ? { props: structuredClone(patch.props) } : {}),
  };
}

function applyEdgePatch(edge: RelationEdge, patch: EdgePatch): RelationEdge {
  return {
    ...edge,
    ...(patch.relation !== undefined ? { relation: patch.relation } : {}),
    ...(patch.label !== undefined ? { label: patch.label } : {}),
    ...(patch.weight !== undefined ? { weight: patch.weight } : {}),
    ...(patch.props !== undefined ? { props: structuredClone(patch.props) } : {}),
  };
}

function inverseNodePatch(node: ConceptNode, patch: NodePatch): NodePatch {
  const inverse: NodePatch = {};
  if (patch.label !== undefined) {
    inverse.label = node.label;
  }
  if (patch.summary !== undefined) {
    inverse.summary = node.summary;
  }
  if (patch.kind !== undefined) {
    inverse.kind = node.kind;
  }
  if (patch.props !== undefined) {
    inverse.props = structuredClone(node.props);
  }
  return inverse;
}

function inverseEdgePatch(edge: RelationEdge, patch: EdgePatch): EdgePatch {
  const inverse: EdgePatch = {};
  if (patch.relation !== undefined) {
    inverse.relation = edge.relation;
  }
  if (patch.label !== undefined) {
    inverse.label = edge.label;
  }
  if (patch.weight !== undefined) {
    inverse.weight = edge.weight;
  }
  if (patch.props !== undefined) {
    inverse.props = structuredClone(edge.props);
  }
  return inverse;
}

function requireNode(nodes: readonly ConceptNode[], id: string): ConceptNode {
  const node = nodes.find((item) => item.id === id);
  if (!node) {
    fail("not_found", `Node ${id} was not found`, { id });
  }
  return node;
}

function requireEdge(edges: readonly RelationEdge[], id: string): RelationEdge {
  const edge = edges.find((item) => item.id === id);
  if (!edge) {
    fail("not_found", `Edge ${id} was not found`, { id });
  }
  return edge;
}

function uniqueIds(nodeIds: readonly string[], label: string): void {
  if (nodeIds.length === 0) {
    fail("validation", label);
  }
  if (new Set(nodeIds).size !== nodeIds.length) {
    fail("validation", "Node ids must be unique");
  }
}

function takeId(nextId: () => string): string {
  const id = nextId();
  if (typeof id !== "string" || id.trim().length === 0) {
    fail("validation", "nextId must return a UUID");
  }
  return id;
}

function copyLabel(label: string, suffix: string): string {
  const combined = `${label}${suffix}`;
  if (combined.length <= LIMITS.nodeLabelMax) {
    return combined;
  }
  return combined.slice(0, LIMITS.nodeLabelMax).trim();
}

function parentByChild(edges: readonly RelationEdge[]): Map<string, string> {
  const parents = new Map<string, string>();
  for (const edge of edges) {
    if (edge.relation === HIERARCHY_RELATION) {
      parents.set(edge.targetNodeId, edge.sourceNodeId);
    }
  }
  return parents;
}

function selectionRoots(
  edges: readonly RelationEdge[],
  nodeIds: readonly string[],
): { roots: string[]; externalParent: string | null } {
  const selected = new Set(nodeIds);
  const parents = parentByChild(edges);
  const roots = nodeIds.filter((id) => {
    const parent = parents.get(id);
    return parent === undefined || !selected.has(parent);
  });
  const external = roots.map((id) => {
    const parent = parents.get(id);
    if (parent === undefined || selected.has(parent)) {
      return null;
    }
    return parent;
  });
  const shared = external[0] ?? null;
  const externalParent =
    shared !== null && external.every((parent) => parent === shared) ? shared : null;
  return { roots, externalParent };
}

type AppliedOps = {
  graph: KnowledgeGraph;
  inverseOps: GraphPatchOp[];
};

function applyOps(graph: KnowledgeGraph, ops: readonly GraphPatchOp[]): AppliedOps {
  const source = parseGraph(graph);
  const parsedOps = parseOps(ops);
  const draft: Draft = {
    nodes: structuredClone(source.nodes),
    edges: structuredClone(source.edges),
    layouts: structuredClone(source.layouts),
  };
  const inverse: GraphPatchOp[] = [];

  for (const op of parsedOps) {
    applyOp(draft, op, inverse, source.projectId);
  }

  const next: KnowledgeGraph = {
    projectId: source.projectId,
    revision: source.revision + 1,
    nodes: draft.nodes,
    edges: draft.edges,
    layouts: draft.layouts,
  };
  const parsed = knowledgeGraphSchema.safeParse(next);
  if (!parsed.success) {
    fail("validation", issueMessage(parsed.error));
  }
  return {
    graph: parsed.data,
    inverseOps: inverse.reverse(),
  };
}

function applyOp(
  draft: Draft,
  op: GraphPatchOp,
  inverse: GraphPatchOp[],
  projectId: string,
): void {
  switch (op.op) {
    case "create_node": {
      if (draft.nodes.some((node) => node.id === op.node.id)) {
        fail("conflict", `Node id ${op.node.id} already exists`, { id: op.node.id });
      }
      if (op.node.projectId !== projectId) {
        fail("validation", "Node projectId does not match the graph");
      }
      inverse.push({ op: "delete_node", nodeId: op.node.id });
      draft.nodes.push(cloneNode(op.node));
      return;
    }
    case "update_node": {
      const index = draft.nodes.findIndex((node) => node.id === op.nodeId);
      if (index < 0) {
        fail("not_found", `Node ${op.nodeId} was not found`, { id: op.nodeId });
      }
      const current = draft.nodes[index];
      if (!current) {
        fail("not_found", `Node ${op.nodeId} was not found`, { id: op.nodeId });
      }
      inverse.push({
        op: "update_node",
        nodeId: op.nodeId,
        patch: inverseNodePatch(current, op.patch),
      });
      draft.nodes[index] = applyNodePatch(current, op.patch);
      return;
    }
    case "delete_node": {
      const index = draft.nodes.findIndex((node) => node.id === op.nodeId);
      if (index < 0) {
        fail("not_found", `Node ${op.nodeId} was not found`, { id: op.nodeId });
      }
      const current = draft.nodes[index];
      if (!current) {
        fail("not_found", `Node ${op.nodeId} was not found`, { id: op.nodeId });
      }
      inverse.push({ op: "create_node", node: cloneNode(current) });
      draft.nodes.splice(index, 1);
      return;
    }
    case "create_edge": {
      if (draft.edges.some((edge) => edge.id === op.edge.id)) {
        fail("conflict", `Edge id ${op.edge.id} already exists`, { id: op.edge.id });
      }
      if (op.edge.projectId !== projectId) {
        fail("validation", "Edge projectId does not match the graph");
      }
      inverse.push({ op: "delete_edge", edgeId: op.edge.id });
      draft.edges.push(cloneEdge(op.edge));
      return;
    }
    case "update_edge": {
      const index = draft.edges.findIndex((edge) => edge.id === op.edgeId);
      if (index < 0) {
        fail("not_found", `Edge ${op.edgeId} was not found`, { id: op.edgeId });
      }
      const current = draft.edges[index];
      if (!current) {
        fail("not_found", `Edge ${op.edgeId} was not found`, { id: op.edgeId });
      }
      inverse.push({
        op: "update_edge",
        edgeId: op.edgeId,
        patch: inverseEdgePatch(current, op.patch),
      });
      draft.edges[index] = applyEdgePatch(current, op.patch);
      return;
    }
    case "delete_edge": {
      const index = draft.edges.findIndex((edge) => edge.id === op.edgeId);
      if (index < 0) {
        fail("not_found", `Edge ${op.edgeId} was not found`, { id: op.edgeId });
      }
      const current = draft.edges[index];
      if (!current) {
        fail("not_found", `Edge ${op.edgeId} was not found`, { id: op.edgeId });
      }
      inverse.push({ op: "create_edge", edge: cloneEdge(current) });
      draft.edges.splice(index, 1);
      return;
    }
    case "set_layout": {
      const index = draft.layouts.findIndex(
        (layout) =>
          layout.nodeId === op.layout.nodeId && layout.viewMode === op.layout.viewMode,
      );
      if (index >= 0) {
        const current = draft.layouts[index];
        if (!current) {
          fail("internal", "Layout index was not found");
        }
        inverse.push({ op: "set_layout", layout: structuredClone(current) });
        draft.layouts[index] = structuredClone(op.layout);
        return;
      }
      inverse.push({
        op: "delete_layout",
        nodeId: op.layout.nodeId,
        viewMode: op.layout.viewMode,
      });
      draft.layouts.push(structuredClone(op.layout));
      return;
    }
    case "delete_layout": {
      const index = draft.layouts.findIndex(
        (layout) => layout.nodeId === op.nodeId && layout.viewMode === op.viewMode,
      );
      if (index < 0) {
        fail(
          "not_found",
          `Layout for node ${op.nodeId} in ${op.viewMode} was not found`,
          { nodeId: op.nodeId, viewMode: op.viewMode },
        );
      }
      const current = draft.layouts[index];
      if (!current) {
        fail(
          "not_found",
          `Layout for node ${op.nodeId} in ${op.viewMode} was not found`,
          { nodeId: op.nodeId, viewMode: op.viewMode },
        );
      }
      inverse.push({ op: "set_layout", layout: structuredClone(current) });
      draft.layouts.splice(index, 1);
      return;
    }
    default: {
      const unreachable: never = op;
      return unreachable;
    }
  }
}

function editTarget(
  target: KnowledgeGraph | GraphHistory,
  build: (graph: KnowledgeGraph) => GraphPatchOp[],
): KnowledgeGraph | GraphHistory {
  if (isHistory(target)) {
    return pushHistory(target, build(target.graph));
  }
  return applyOps(target, build(target)).graph;
}

const MAX_UNDO_HISTORY = 100;

function pushHistory(history: GraphHistory, ops: GraphPatchOp[]): GraphHistory {
  const applied = applyOps(history.graph, ops);
  const entry: HistoryEntry = {
    forwardOps: structuredClone(ops),
    inverseOps: applied.inverseOps,
  };
  const nextPast = [...history.past, entry];
  return {
    graph: applied.graph,
    past:
      nextPast.length > MAX_UNDO_HISTORY
        ? nextPast.slice(nextPast.length - MAX_UNDO_HISTORY)
        : nextPast,
    future: [],
  };
}

/**
 * Apply one wire patch. `baseRevision` must match `graph.revision`.
 * A successful patch bumps revision by one.
 */
export function applyPatch(graph: KnowledgeGraph, patch: unknown): KnowledgeGraph {
  const parsed = parsePatch(patch);
  if (parsed.projectId !== graph.projectId) {
    fail("validation", "Patch projectId does not match the graph");
  }
  if (parsed.baseRevision !== graph.revision) {
    fail("conflict", "Stale graph revision", {
      baseRevision: parsed.baseRevision,
      revision: graph.revision,
    });
  }
  return applyOps(graph, parsed.ops).graph;
}

export function addNode(history: GraphHistory, node: ConceptNode): GraphHistory;
export function addNode(graph: KnowledgeGraph, node: ConceptNode): KnowledgeGraph;
export function addNode(
  target: KnowledgeGraph | GraphHistory,
  node: ConceptNode,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, () => [{ op: "create_node", node }]);
}

export function updateNode(
  history: GraphHistory,
  nodeId: string,
  patch: NodePatch,
): GraphHistory;
export function updateNode(
  graph: KnowledgeGraph,
  nodeId: string,
  patch: NodePatch,
): KnowledgeGraph;
export function updateNode(
  target: KnowledgeGraph | GraphHistory,
  nodeId: string,
  patch: NodePatch,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, () => [{ op: "update_node", nodeId, patch }]);
}

export function removeNode(history: GraphHistory, nodeId: string): GraphHistory;
export function removeNode(graph: KnowledgeGraph, nodeId: string): KnowledgeGraph;
export function removeNode(
  target: KnowledgeGraph | GraphHistory,
  nodeId: string,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => removeNodeOps(graph, nodeId));
}

function removeNodeOps(graph: KnowledgeGraph, nodeId: string): GraphPatchOp[] {
  requireNode(graph.nodes, nodeId);
  const ops: GraphPatchOp[] = [];
  for (const edge of graph.edges) {
    if (edge.sourceNodeId === nodeId || edge.targetNodeId === nodeId) {
      ops.push({ op: "delete_edge", edgeId: edge.id });
    }
  }
  for (const layout of graph.layouts) {
    if (layout.nodeId === nodeId) {
      ops.push({ op: "delete_layout", nodeId, viewMode: layout.viewMode });
    }
  }
  ops.push({ op: "delete_node", nodeId });
  return ops;
}

export function addEdge(history: GraphHistory, edge: RelationEdge): GraphHistory;
export function addEdge(graph: KnowledgeGraph, edge: RelationEdge): KnowledgeGraph;
export function addEdge(
  target: KnowledgeGraph | GraphHistory,
  edge: RelationEdge,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, () => [{ op: "create_edge", edge }]);
}

export function updateEdge(
  history: GraphHistory,
  edgeId: string,
  patch: EdgePatch,
): GraphHistory;
export function updateEdge(
  graph: KnowledgeGraph,
  edgeId: string,
  patch: EdgePatch,
): KnowledgeGraph;
export function updateEdge(
  target: KnowledgeGraph | GraphHistory,
  edgeId: string,
  patch: EdgePatch,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, () => [{ op: "update_edge", edgeId, patch }]);
}

export function removeEdge(history: GraphHistory, edgeId: string): GraphHistory;
export function removeEdge(graph: KnowledgeGraph, edgeId: string): KnowledgeGraph;
export function removeEdge(
  target: KnowledgeGraph | GraphHistory,
  edgeId: string,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => {
    requireEdge(graph.edges, edgeId);
    return [{ op: "delete_edge", edgeId }];
  });
}

export function connect(history: GraphHistory, input: ConnectInput): GraphHistory;
export function connect(graph: KnowledgeGraph, input: ConnectInput): KnowledgeGraph;
export function connect(
  target: KnowledgeGraph | GraphHistory,
  input: ConnectInput,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => [
    { op: "create_edge", edge: edgeFromConnect(graph, input) },
  ]);
}

function edgeFromConnect(graph: KnowledgeGraph, input: ConnectInput): RelationEdge {
  return {
    id: input.id,
    projectId: graph.projectId,
    sourceNodeId: input.sourceNodeId,
    targetNodeId: input.targetNodeId,
    relation: input.relation,
    label: input.label ?? null,
    weight: input.weight ?? null,
    props: input.props ?? {},
    sourceIds: input.sourceIds ?? [],
    origin: input.origin ?? "user",
    createdAt: input.createdAt,
    updatedAt: input.updatedAt,
  };
}

export function disconnect(history: GraphHistory, input: DisconnectInput): GraphHistory;
export function disconnect(graph: KnowledgeGraph, input: DisconnectInput): KnowledgeGraph;
export function disconnect(
  target: KnowledgeGraph | GraphHistory,
  input: DisconnectInput,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => disconnectOps(graph, input));
}

function disconnectOps(graph: KnowledgeGraph, input: DisconnectInput): GraphPatchOp[] {
  const matches = graph.edges.filter((edge) => {
    if (
      edge.sourceNodeId !== input.sourceNodeId ||
      edge.targetNodeId !== input.targetNodeId
    ) {
      return false;
    }
    return input.relation === undefined || edge.relation === input.relation;
  });
  if (matches.length === 0) {
    fail("not_found", "No matching edge was found", {
      sourceNodeId: input.sourceNodeId,
      targetNodeId: input.targetNodeId,
      relation: input.relation ?? null,
    });
  }
  return matches.map((edge) => ({ op: "delete_edge", edgeId: edge.id }));
}

/**
 * Copy the induced subgraph. Edges with an endpoint outside the selection
 * are not copied. Layouts move 32 units down and right.
 */
export function duplicate(history: GraphHistory, input: DuplicateInput): GraphHistory;
export function duplicate(graph: KnowledgeGraph, input: DuplicateInput): KnowledgeGraph;
export function duplicate(
  target: KnowledgeGraph | GraphHistory,
  input: DuplicateInput,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => duplicateOps(graph, input));
}

function duplicateOps(graph: KnowledgeGraph, input: DuplicateInput): GraphPatchOp[] {
  uniqueIds(input.nodeIds, "Select at least one node to duplicate");
  const selected = new Set(input.nodeIds);
  for (const id of input.nodeIds) {
    requireNode(graph.nodes, id);
  }
  const suffix = input.labelSuffix ?? " copy";
  const idMap = new Map<string, string>();
  const ops: GraphPatchOp[] = [];
  for (const id of input.nodeIds) {
    const node = requireNode(graph.nodes, id);
    const nextId = takeId(input.nextId);
    idMap.set(id, nextId);
    ops.push({
      op: "create_node",
      node: {
        ...cloneNode(node),
        id: nextId,
        projectId: graph.projectId,
        label: copyLabel(node.label, suffix),
        createdAt: input.now,
        updatedAt: input.now,
      },
    });
  }
  for (const edge of graph.edges) {
    if (!selected.has(edge.sourceNodeId) || !selected.has(edge.targetNodeId)) {
      continue;
    }
    const sourceNodeId = idMap.get(edge.sourceNodeId);
    const targetNodeId = idMap.get(edge.targetNodeId);
    if (!sourceNodeId || !targetNodeId) {
      fail("internal", "Duplicate id map is missing a node");
    }
    ops.push({
      op: "create_edge",
      edge: {
        ...cloneEdge(edge),
        id: takeId(input.nextId),
        projectId: graph.projectId,
        sourceNodeId,
        targetNodeId,
        createdAt: input.now,
        updatedAt: input.now,
      },
    });
  }
  for (const layout of graph.layouts) {
    const nodeId = idMap.get(layout.nodeId);
    if (!nodeId) {
      continue;
    }
    ops.push({
      op: "set_layout",
      layout: {
        ...layout,
        nodeId,
        x: layout.x + DUPLICATE_LAYOUT_OFFSET,
        y: layout.y + DUPLICATE_LAYOUT_OFFSET,
      },
    });
  }
  return ops;
}

/**
 * Wrap the selection under a new node.
 * A selection root is a selected node whose parent is missing or outside the
 * selection. Internal parent_of links stay. When every root shares one
 * external parent, that parent adopts the group. Otherwise the group is a root.
 */
export function group(history: GraphHistory, input: GroupInput): GraphHistory;
export function group(graph: KnowledgeGraph, input: GroupInput): KnowledgeGraph;
export function group(
  target: KnowledgeGraph | GraphHistory,
  input: GroupInput,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => groupOps(graph, input));
}

function groupOps(graph: KnowledgeGraph, input: GroupInput): GraphPatchOp[] {
  uniqueIds(input.nodeIds, "Select at least one node to group");
  if (input.nodeIds.includes(input.group.id)) {
    fail("validation", "Group node cannot be a member of the selection");
  }
  for (const id of input.nodeIds) {
    requireNode(graph.nodes, id);
  }
  const { roots, externalParent } = selectionRoots(graph.edges, input.nodeIds);
  const ops: GraphPatchOp[] = [{ op: "create_node", node: input.group }];
  const parents = parentByChild(graph.edges);
  for (const root of roots) {
    const parent = parents.get(root);
    if (parent === undefined || input.nodeIds.includes(parent)) {
      continue;
    }
    const edge = graph.edges.find(
      (item) =>
        item.relation === HIERARCHY_RELATION &&
        item.sourceNodeId === parent &&
        item.targetNodeId === root,
    );
    if (edge) {
      ops.push({ op: "delete_edge", edgeId: edge.id });
    }
  }
  if (externalParent) {
    ops.push({
      op: "create_edge",
      edge: hierarchyEdge(
        graph,
        takeId(input.nextId),
        externalParent,
        input.group.id,
        input.group,
      ),
    });
  }
  for (const root of roots) {
    ops.push({
      op: "create_edge",
      edge: hierarchyEdge(graph, takeId(input.nextId), input.group.id, root, input.group),
    });
  }
  return ops;
}

function hierarchyEdge(
  graph: KnowledgeGraph,
  id: string,
  sourceNodeId: string,
  targetNodeId: string,
  group: ConceptNode,
): RelationEdge {
  return {
    id,
    projectId: graph.projectId,
    sourceNodeId,
    targetNodeId,
    relation: HIERARCHY_RELATION,
    label: null,
    weight: null,
    props: {},
    sourceIds: [],
    origin: group.origin,
    createdAt: group.createdAt,
    updatedAt: group.updatedAt,
  };
}

/**
 * Remove a group node. Direct children keep their own descendants.
 * When the group has a parent, that parent adopts each direct child.
 */
export function ungroup(history: GraphHistory, input: UngroupInput): GraphHistory;
export function ungroup(graph: KnowledgeGraph, input: UngroupInput): KnowledgeGraph;
export function ungroup(
  target: KnowledgeGraph | GraphHistory,
  input: UngroupInput,
): KnowledgeGraph | GraphHistory {
  return editTarget(target, (graph) => ungroupOps(graph, input));
}

function ungroupOps(graph: KnowledgeGraph, input: UngroupInput): GraphPatchOp[] {
  requireNode(graph.nodes, input.nodeId);
  const childEdges = graph.edges.filter(
    (edge) => edge.sourceNodeId === input.nodeId && edge.relation === HIERARCHY_RELATION,
  );
  if (childEdges.length === 0) {
    fail("validation", "Node has no children to ungroup");
  }
  const parentEdge = graph.edges.find(
    (edge) => edge.targetNodeId === input.nodeId && edge.relation === HIERARCHY_RELATION,
  );
  const removed = new Set<string>(childEdges.map((edge) => edge.id));
  if (parentEdge) {
    removed.add(parentEdge.id);
  }
  const ops: GraphPatchOp[] = [];
  for (const edge of childEdges) {
    ops.push({ op: "delete_edge", edgeId: edge.id });
  }
  if (parentEdge) {
    ops.push({ op: "delete_edge", edgeId: parentEdge.id });
    for (const child of childEdges) {
      ops.push({
        op: "create_edge",
        edge: {
          ...cloneEdge(child),
          id: takeId(input.nextId),
          projectId: graph.projectId,
          sourceNodeId: parentEdge.sourceNodeId,
          targetNodeId: child.targetNodeId,
          createdAt: input.now,
          updatedAt: input.now,
        },
      });
    }
  }
  for (const edge of graph.edges) {
    if (removed.has(edge.id)) {
      continue;
    }
    if (edge.sourceNodeId === input.nodeId || edge.targetNodeId === input.nodeId) {
      ops.push({ op: "delete_edge", edgeId: edge.id });
    }
  }
  for (const layout of graph.layouts) {
    if (layout.nodeId === input.nodeId) {
      ops.push({
        op: "delete_layout",
        nodeId: input.nodeId,
        viewMode: layout.viewMode,
      });
    }
  }
  ops.push({ op: "delete_node", nodeId: input.nodeId });
  return ops;
}

/**
 * Case-insensitive lookup over labels, summaries, kinds, and relations.
 * Hits alias the graph and must be treated as read-only. A blank query returns
 * no hits. Props are not searched.
 */
export function search(graph: KnowledgeGraph, query: string): SearchHit[] {
  const needle = query.trim().toLowerCase();
  if (needle.length === 0) {
    return [];
  }
  const hits: SearchHit[] = [];
  for (const node of graph.nodes) {
    if (nodeHaystack(node).includes(needle)) {
      hits.push({ match: "node", node });
    }
  }
  for (const edge of graph.edges) {
    const haystack = `${edge.label ?? ""}\n${edge.relation}`.toLowerCase();
    if (haystack.includes(needle)) {
      hits.push({ match: "edge", edge });
    }
  }
  return hits;
}

function nodeHaystack(node: ConceptNode): string {
  return `${node.label}\n${node.summary ?? ""}\n${node.kind}`.toLowerCase();
}

/**
 * Projection of the graph. Revision is unchanged and the result must not be
 * saved as the project graph. Text keeps matching nodes and the edges between
 * them. Relation and origin filters then drop edges. Node kind and origin
 * filters drop nodes first.
 */
export function filter(graph: KnowledgeGraph, criteria: GraphFilter): KnowledgeGraph {
  const source = parseGraph(graph);
  const needle = criteria.text?.trim().toLowerCase() ?? "";
  const kinds = allowSet(criteria.kinds, nodeKindSchema, "node kind");
  const relations = allowSet(criteria.relations, relationKindSchema, "relation");
  const origins = allowSet(criteria.origins, originSchema, "origin");
  const nodes = source.nodes.filter((node) => {
    if (kinds && !kinds.has(node.kind)) {
      return false;
    }
    if (origins && !origins.has(node.origin)) {
      return false;
    }
    if (needle.length > 0 && !nodeHaystack(node).includes(needle)) {
      return false;
    }
    return true;
  });
  const nodeIds = new Set(nodes.map((node) => node.id));
  const edges = source.edges.filter((edge) => {
    if (!nodeIds.has(edge.sourceNodeId) || !nodeIds.has(edge.targetNodeId)) {
      return false;
    }
    if (relations && !relations.has(edge.relation)) {
      return false;
    }
    if (origins && !origins.has(edge.origin)) {
      return false;
    }
    return true;
  });
  const layouts = source.layouts.filter((layout) => nodeIds.has(layout.nodeId));
  const projected: KnowledgeGraph = {
    projectId: source.projectId,
    revision: source.revision,
    nodes,
    edges,
    layouts,
  };
  const parsed = knowledgeGraphSchema.safeParse(structuredClone(projected));
  if (!parsed.success) {
    fail("internal", "Filter produced an invalid graph");
  }
  return parsed.data;
}

function allowSet<T extends string>(
  values: readonly T[] | undefined,
  schema: z.ZodType<T>,
  label: string,
): Set<T> | null {
  if (!values) {
    return null;
  }
  for (const value of values) {
    if (!schema.safeParse(value).success) {
      fail("validation", `Unknown ${label} ${String(value)}`);
    }
  }
  return new Set(values);
}

export function createHistory(graph: KnowledgeGraph): GraphHistory {
  return { graph: parseGraph(graph), past: [], future: [] };
}

/** Record a wire patch on the undo stack and clear redo. */
export function commit(history: GraphHistory, patch: unknown): GraphHistory {
  const parsed = parsePatch(patch);
  if (parsed.projectId !== history.graph.projectId) {
    fail("validation", "Patch projectId does not match the graph");
  }
  if (parsed.baseRevision !== history.graph.revision) {
    fail("conflict", "Stale graph revision", {
      baseRevision: parsed.baseRevision,
      revision: history.graph.revision,
    });
  }
  return pushHistory(history, parsed.ops);
}

export function canUndo(history: GraphHistory): boolean {
  return history.past.length > 0;
}

export function canRedo(history: GraphHistory): boolean {
  return history.future.length > 0;
}

export function undo(history: GraphHistory): GraphHistory {
  const entry = history.past[history.past.length - 1];
  if (!entry) {
    fail("conflict", "Nothing to undo");
  }
  const applied = applyOps(history.graph, entry.inverseOps);
  return {
    graph: applied.graph,
    past: history.past.slice(0, -1),
    future: [...history.future, entry],
  };
}

export function redo(history: GraphHistory): GraphHistory {
  const entry = history.future[history.future.length - 1];
  if (!entry) {
    fail("conflict", "Nothing to redo");
  }
  const applied = applyOps(history.graph, entry.forwardOps);
  return {
    graph: applied.graph,
    past: [...history.past, entry],
    future: history.future.slice(0, -1),
  };
}
