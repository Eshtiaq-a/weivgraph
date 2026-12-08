import type { AiGraphResponse } from "@/contracts/ai";
import { LIMITS } from "@/domain/limits";
import {
  HIERARCHY_RELATION,
  type ConceptNode,
  type GraphPatchOp,
  type KnowledgeGraph,
  type RelationEdge,
} from "./schema";

export type ProposalSelection = {
  /** Selected proposal node `tempId`s to accept. Omit to accept all nodes. */
  nodeTempIds?: ReadonlySet<string>;
  /** Selected proposal edge `tempId`s to accept. Omit to accept all edges. */
  edgeTempIds?: ReadonlySet<string>;
  /** Selected node removal UUIDs to accept. Omit to accept all removals. */
  removedNodeIds?: ReadonlySet<string>;
  /** Selected edge removal UUIDs to accept. Omit to accept all removals. */
  removedEdgeIds?: ReadonlySet<string>;
};

export type BuiltProposalOps = {
  ops: GraphPatchOp[];
  createdNodeIds: string[];
  createdEdgeIds: string[];
  warnings: string[];
};

export type BuildProposalOptions = {
  selection?: ProposalSelection;
  nextId?: () => string;
  now?: string;
};

/**
 * Convert an `AiGraphResponse` proposal (or user-selected subset) into
 * validated `GraphPatchOp[]` against `graph`.
 *
 * Guarantees:
 * - Maps every accepted `tempId` to a fresh UUID.
 * - Drops edges whose endpoints were excluded or deleted.
 * - Deduplicates against existing graph edges (`source\0target\0relation`).
 * - Enforces `parent_of` invariants (at most 1 incoming parent per node, no cycles)
 *   by demoting conflicting `parent_of` edges to `related_to` with a warning.
 * - Respects `LIMITS.maxNodesPerGraph` and `LIMITS.maxEdgesPerGraph`.
 */
export function proposalToPatchOps(
  graph: KnowledgeGraph,
  proposal: AiGraphResponse,
  options: BuildProposalOptions = {},
): BuiltProposalOps {
  const nextId = options.nextId ?? (() => crypto.randomUUID());
  const now = options.now ?? new Date().toISOString();
  const sel = options.selection;
  const warnings: string[] = [];

  const existingNodes = new Map(graph.nodes.map((n) => [n.id, n]));
  const existingEdges = new Map(graph.edges.map((e) => [e.id, e]));

  const removedNodeSet = new Set<string>();
  for (const id of proposal.removedNodeIds) {
    if ((sel?.removedNodeIds ? sel.removedNodeIds.has(id) : true) && existingNodes.has(id)) {
      removedNodeSet.add(id);
    }
  }

  const removedEdgeSet = new Set<string>();
  for (const id of proposal.removedEdgeIds) {
    if ((sel?.removedEdgeIds ? sel.removedEdgeIds.has(id) : true) && existingEdges.has(id)) {
      const edge = existingEdges.get(id)!;
      if (!removedNodeSet.has(edge.sourceNodeId) && !removedNodeSet.has(edge.targetNodeId)) {
        removedEdgeSet.add(id);
      }
    }
  }

  const survivingNodeIds = new Set<string>();
  for (const id of existingNodes.keys()) {
    if (!removedNodeSet.has(id)) {
      survivingNodeIds.add(id);
    }
  }

  const edgeIdentities = new Set<string>();
  const parentOfTarget = new Map<string, string>(); // childId -> parentId
  const childrenByParent = new Map<string, Set<string>>();

  for (const edge of graph.edges) {
    if (
      removedEdgeSet.has(edge.id) ||
      removedNodeSet.has(edge.sourceNodeId) ||
      removedNodeSet.has(edge.targetNodeId)
    ) {
      continue;
    }
    edgeIdentities.add(`${edge.sourceNodeId}\0${edge.targetNodeId}\0${edge.relation}`);
    if (edge.relation === HIERARCHY_RELATION) {
      parentOfTarget.set(edge.targetNodeId, edge.sourceNodeId);
      const kids = childrenByParent.get(edge.sourceNodeId) ?? new Set<string>();
      kids.add(edge.targetNodeId);
      childrenByParent.set(edge.sourceNodeId, kids);
    }
  }

  const maxNewNodes = Math.max(0, LIMITS.maxNodesPerGraph - survivingNodeIds.size);
  const tempToUuid = new Map<string, string>();
  const createNodeOps: GraphPatchOp[] = [];
  const createdNodeIds: string[] = [];

  for (const pNode of proposal.nodes) {
    if (sel?.nodeTempIds && !sel.nodeTempIds.has(pNode.tempId)) {
      continue;
    }
    if (createNodeOps.length >= maxNewNodes) {
      warnings.push(`Reached graph limit of ${LIMITS.maxNodesPerGraph} nodes; remaining nodes skipped.`);
      break;
    }
    const id = nextId();
    tempToUuid.set(pNode.tempId, id);
    survivingNodeIds.add(id);
    createdNodeIds.push(id);
    const node: ConceptNode = {
      id,
      projectId: graph.projectId,
      label: pNode.label.trim(),
      summary: pNode.summary ?? null,
      kind: pNode.kind,
      props: pNode.props ?? {},
      sourceIds: pNode.sourceIds ?? [],
      origin: "ai",
      createdAt: now,
      updatedAt: now,
    };
    createNodeOps.push({ op: "create_node", node });
  }

  const resolveRef = (ref: string): string | null => {
    const mapped = tempToUuid.get(ref);
    if (mapped) return mapped;
    if (survivingNodeIds.has(ref)) return ref;
    return null;
  };

  const wouldCreateHierarchyCycle = (parentId: string, childId: string): boolean => {
    if (parentId === childId) return true;
    // Walk descendants of childId; if parentId is reachable, adding parentId -> childId cycles.
    const stack = [childId];
    const seen = new Set<string>();
    while (stack.length > 0) {
      const cur = stack.pop()!;
      if (cur === parentId) return true;
      if (seen.has(cur)) continue;
      seen.add(cur);
      for (const kid of childrenByParent.get(cur) ?? []) {
        stack.push(kid);
      }
    }
    return false;
  };

  const survivingEdgeCount = edgeIdentities.size;
  const maxNewEdges = Math.max(0, LIMITS.maxEdgesPerGraph - survivingEdgeCount);
  const createEdgeOps: GraphPatchOp[] = [];
  const createdEdgeIds: string[] = [];

  for (const pEdge of proposal.edges) {
    if (sel?.edgeTempIds && !sel.edgeTempIds.has(pEdge.tempId)) {
      continue;
    }
    if (createEdgeOps.length >= maxNewEdges) {
      warnings.push(`Reached graph limit of ${LIMITS.maxEdgesPerGraph} edges; remaining edges skipped.`);
      break;
    }
    const sourceNodeId = resolveRef(pEdge.sourceRef);
    const targetNodeId = resolveRef(pEdge.targetRef);
    if (!sourceNodeId || !targetNodeId || sourceNodeId === targetNodeId) {
      continue;
    }

    const relation = pEdge.relation;
    if (edgeIdentities.has(`${sourceNodeId}\0${targetNodeId}\0${relation}`)) {
      continue;
    }

    let finalRelation = relation;
    if (finalRelation === HIERARCHY_RELATION) {
      if (parentOfTarget.has(targetNodeId) || wouldCreateHierarchyCycle(sourceNodeId, targetNodeId)) {
        finalRelation = "related_to";
        warnings.push("Demoted a conflicting hierarchy edge to 'related_to' to keep a clean tree.");
      }
    }

    const identity = `${sourceNodeId}\0${targetNodeId}\0${finalRelation}`;
    if (edgeIdentities.has(identity)) {
      continue;
    }
    edgeIdentities.add(identity);
    if (finalRelation === HIERARCHY_RELATION) {
      parentOfTarget.set(targetNodeId, sourceNodeId);
      const kids = childrenByParent.get(sourceNodeId) ?? new Set<string>();
      kids.add(targetNodeId);
      childrenByParent.set(sourceNodeId, kids);
    }

    const id = nextId();
    createdEdgeIds.push(id);
    const edge: RelationEdge = {
      id,
      projectId: graph.projectId,
      sourceNodeId,
      targetNodeId,
      relation: finalRelation,
      label: pEdge.label ?? null,
      weight: pEdge.weight ?? null,
      props: pEdge.props ?? {},
      sourceIds: [],
      origin: "ai",
      createdAt: now,
      updatedAt: now,
    };
    createEdgeOps.push({ op: "create_edge", edge });
  }

  const allRemovedEdgeIds = new Set<string>(removedEdgeSet);
  for (const edge of graph.edges) {
    if (removedNodeSet.has(edge.sourceNodeId) || removedNodeSet.has(edge.targetNodeId)) {
      allRemovedEdgeIds.add(edge.id);
    }
  }

  const deleteEdgeOps: GraphPatchOp[] = [...allRemovedEdgeIds].map((edgeId) => ({
    op: "delete_edge",
    edgeId,
  }));
  const deleteLayoutOps: GraphPatchOp[] = graph.layouts
    .filter((layout) => removedNodeSet.has(layout.nodeId))
    .map((layout) => ({
      op: "delete_layout",
      nodeId: layout.nodeId,
      viewMode: layout.viewMode,
    }));
  const deleteNodeOps: GraphPatchOp[] = [...removedNodeSet].map((nodeId) => ({
    op: "delete_node",
    nodeId,
  }));

  return {
    ops: [
      ...deleteEdgeOps,
      ...deleteLayoutOps,
      ...deleteNodeOps,
      ...createNodeOps,
      ...createEdgeOps,
    ],
    createdNodeIds,
    createdEdgeIds,
    warnings,
  };
}
