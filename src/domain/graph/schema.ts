import { z } from "zod";
import { LIMITS } from "@/domain/limits";
import { isoDateTimeSchema } from "@/domain/time";

/**
 * Canonical knowledge-graph contract.
 * This module is the source of truth for graph shapes. Do not import React,
 * React Flow / XYFlow, ELK, or Tauri from here. View libraries adapt these types
 * at the boundary in a later change; they are not the domain model.
 */

export const VIEW_MODES = [
  "mind_map",
  "tree",
  "knowledge_graph",
  "concept_cards",
] as const;
export const viewModeSchema = z.enum(VIEW_MODES);
export type ViewMode = z.infer<typeof viewModeSchema>;

/** First editable surface. Other modes are projections over the same graph. */
export const DEFAULT_VIEW_MODE = "knowledge_graph" satisfies ViewMode;

export const NODE_KINDS = ["concept", "fact", "person", "event"] as const;
export const nodeKindSchema = z.enum(NODE_KINDS);
export type NodeKind = z.infer<typeof nodeKindSchema>;

export const RELATION_KINDS = [
  "related_to",
  "parent_of",
  "supports",
  "contradicts",
  "example_of",
  "derived_from",
] as const;
export const relationKindSchema = z.enum(RELATION_KINDS);
export type RelationKind = z.infer<typeof relationKindSchema>;

/** Edge kind that defines Tree and Mind Map parent links. At most one parent. */
export const HIERARCHY_RELATION = "parent_of" satisfies RelationKind;

export const ORIGIN_KINDS = ["user", "ai", "import"] as const;
export const originSchema = z.enum(ORIGIN_KINDS);
export type Origin = z.infer<typeof originSchema>;

export const propsRecordSchema = z.record(
  z.string().min(1).max(LIMITS.propsKeyMax),
  z.unknown(),
);

function checkProps(value: Record<string, unknown>, ctx: z.RefinementCtx): void {
  if (Object.keys(value).length > LIMITS.propsKeysMax) {
    ctx.addIssue({
      code: z.ZodIssueCode.custom,
      message: `props accepts at most ${LIMITS.propsKeysMax} keys`,
    });
  }
  try {
    if (JSON.stringify(value).length > LIMITS.propsJsonMaxBytes) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: `props JSON exceeds ${LIMITS.propsJsonMaxBytes} bytes`,
      });
    }
  } catch {
    ctx.addIssue({
      code: z.ZodIssueCode.custom,
      message: "props are not JSON-serializable",
    });
  }
}

export const propsSchema = propsRecordSchema.default({}).superRefine(checkProps);

export const conceptNodeSchema = z
  .object({
    id: z.string().uuid(),
    projectId: z.string().uuid(),
    label: z.string().trim().min(1).max(LIMITS.nodeLabelMax),
    summary: z.string().max(LIMITS.nodeSummaryMax).nullable().default(null),
    kind: nodeKindSchema,
    props: propsSchema,
    sourceIds: z.array(z.string().uuid()).max(LIMITS.sourceIdsPerEntity).default([]),
    origin: originSchema,
    createdAt: isoDateTimeSchema,
    updatedAt: isoDateTimeSchema,
  })
  .strict();

export type ConceptNode = z.infer<typeof conceptNodeSchema>;

export const relationEdgeSchema = z
  .object({
    id: z.string().uuid(),
    projectId: z.string().uuid(),
    sourceNodeId: z.string().uuid(),
    targetNodeId: z.string().uuid(),
    relation: relationKindSchema,
    label: z.string().max(LIMITS.edgeLabelMax).nullable().default(null),
    weight: z.number().finite().min(0).max(1).nullable().default(null),
    props: propsSchema,
    sourceIds: z.array(z.string().uuid()).max(LIMITS.sourceIdsPerEntity).default([]),
    origin: originSchema,
    createdAt: isoDateTimeSchema,
    updatedAt: isoDateTimeSchema,
  })
  .strict()
  .superRefine((edge, ctx) => {
    if (edge.sourceNodeId === edge.targetNodeId) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Self-edges are not allowed",
        path: ["targetNodeId"],
      });
    }
  });

export type RelationEdge = z.infer<typeof relationEdgeSchema>;

export const layoutPositionSchema = z
  .object({
    nodeId: z.string().uuid(),
    viewMode: viewModeSchema,
    x: z.number().finite(),
    y: z.number().finite(),
    width: z.number().finite().positive().nullable().default(null),
    height: z.number().finite().positive().nullable().default(null),
  })
  .strict();

export type LayoutPosition = z.infer<typeof layoutPositionSchema>;

const nodePatchSchema = z
  .object({
    label: z.string().trim().min(1).max(LIMITS.nodeLabelMax).optional(),
    summary: z.string().max(LIMITS.nodeSummaryMax).nullable().optional(),
    kind: nodeKindSchema.optional(),
    props: propsRecordSchema.optional().superRefine((value, ctx) => {
      if (value) {
        checkProps(value, ctx);
      }
    }),
  })
  .strict()
  .refine((patch) => Object.keys(patch).length > 0, { message: "Node patch is empty" });

const edgePatchSchema = z
  .object({
    relation: relationKindSchema.optional(),
    label: z.string().max(LIMITS.edgeLabelMax).nullable().optional(),
    weight: z.number().finite().min(0).max(1).nullable().optional(),
    props: propsRecordSchema.optional().superRefine((value, ctx) => {
      if (value) {
        checkProps(value, ctx);
      }
    }),
  })
  .strict()
  .refine((patch) => Object.keys(patch).length > 0, { message: "Edge patch is empty" });

export const graphPatchOpSchema = z.discriminatedUnion("op", [
  z.object({ op: z.literal("create_node"), node: conceptNodeSchema }).strict(),
  z
    .object({
      op: z.literal("update_node"),
      nodeId: z.string().uuid(),
      patch: nodePatchSchema,
    })
    .strict(),
  z.object({ op: z.literal("delete_node"), nodeId: z.string().uuid() }).strict(),
  z.object({ op: z.literal("create_edge"), edge: relationEdgeSchema }).strict(),
  z
    .object({
      op: z.literal("update_edge"),
      edgeId: z.string().uuid(),
      patch: edgePatchSchema,
    })
    .strict(),
  z.object({ op: z.literal("delete_edge"), edgeId: z.string().uuid() }).strict(),
  z.object({ op: z.literal("set_layout"), layout: layoutPositionSchema }).strict(),
  z
    .object({
      op: z.literal("delete_layout"),
      nodeId: z.string().uuid(),
      viewMode: viewModeSchema,
    })
    .strict(),
]);

export type GraphPatchOp = z.infer<typeof graphPatchOpSchema>;

export const graphPatchSchema = z
  .object({
    projectId: z.string().uuid(),
    /** Host rejects the patch with `conflict` when this is not the current revision. */
    baseRevision: z.number().int().nonnegative(),
    ops: z.array(graphPatchOpSchema).min(1).max(LIMITS.maxPatchOps),
  })
  .strict();

export type GraphPatch = z.infer<typeof graphPatchSchema>;

export const knowledgeGraphSchema = z
  .object({
    projectId: z.string().uuid(),
    revision: z.number().int().nonnegative(),
    nodes: z.array(conceptNodeSchema).max(LIMITS.maxNodesPerGraph),
    edges: z.array(relationEdgeSchema).max(LIMITS.maxEdgesPerGraph),
    layouts: z.array(layoutPositionSchema).max(LIMITS.maxLayoutsPerGraph),
  })
  .strict()
  .superRefine((graph, ctx) => {
    const nodeIds = new Set<string>();
    for (const node of graph.nodes) {
      if (node.projectId !== graph.projectId) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Node projectId does not match the graph",
          path: ["nodes"],
        });
      }
      if (nodeIds.has(node.id)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: `Duplicate node id ${node.id}`,
          path: ["nodes"],
        });
      }
      nodeIds.add(node.id);
    }

    const edgeIds = new Set<string>();
    const edgeIdentity = new Set<string>();
    const incomingParents = new Map<string, number>();
    const childrenByParent = new Map<string, string[]>();

    for (const edge of graph.edges) {
      if (edge.projectId !== graph.projectId) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Edge projectId does not match the graph",
          path: ["edges"],
        });
      }
      if (edgeIds.has(edge.id)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: `Duplicate edge id ${edge.id}`,
          path: ["edges"],
        });
      }
      edgeIds.add(edge.id);
      if (!nodeIds.has(edge.sourceNodeId) || !nodeIds.has(edge.targetNodeId)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Edge endpoint is not in the graph",
          path: ["edges"],
        });
      }
      const identity = `${edge.sourceNodeId}\0${edge.targetNodeId}\0${edge.relation}`;
      if (edgeIdentity.has(identity)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Duplicate edge for the same endpoints and relation",
          path: ["edges"],
        });
      }
      edgeIdentity.add(identity);
      if (edge.relation === HIERARCHY_RELATION) {
        incomingParents.set(
          edge.targetNodeId,
          (incomingParents.get(edge.targetNodeId) ?? 0) + 1,
        );
        const children = childrenByParent.get(edge.sourceNodeId) ?? [];
        children.push(edge.targetNodeId);
        childrenByParent.set(edge.sourceNodeId, children);
      }
    }

    for (const [nodeId, count] of incomingParents) {
      if (count > 1) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: `Node ${nodeId} has more than one ${HIERARCHY_RELATION} parent`,
          path: ["edges"],
        });
      }
    }

    if (hasHierarchyCycle(childrenByParent)) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: `${HIERARCHY_RELATION} edges must be acyclic`,
        path: ["edges"],
      });
    }

    const layoutKeys = new Set<string>();
    for (const layout of graph.layouts) {
      if (!nodeIds.has(layout.nodeId)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Layout refers to a missing node",
          path: ["layouts"],
        });
      }
      const key = `${layout.nodeId}\0${layout.viewMode}`;
      if (layoutKeys.has(key)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          message: "Duplicate layout for the same node and view",
          path: ["layouts"],
        });
      }
      layoutKeys.add(key);
    }
  });

export type KnowledgeGraph = z.infer<typeof knowledgeGraphSchema>;

export function parseKnowledgeGraph(input: unknown): KnowledgeGraph {
  return knowledgeGraphSchema.parse(input);
}

function hasHierarchyCycle(childrenByParent: Map<string, string[]>): boolean {
  const visiting = new Set<string>();
  const visited = new Set<string>();

  function walk(id: string): boolean {
    if (visiting.has(id)) {
      return true;
    }
    if (visited.has(id)) {
      return false;
    }
    visiting.add(id);
    for (const child of childrenByParent.get(id) ?? []) {
      if (walk(child)) {
        return true;
      }
    }
    visiting.delete(id);
    visited.add(id);
    return false;
  }

  for (const id of childrenByParent.keys()) {
    if (walk(id)) {
      return true;
    }
  }
  return false;
}
