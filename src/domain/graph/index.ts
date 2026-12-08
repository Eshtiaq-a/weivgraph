export {
  DEFAULT_VIEW_MODE,
  HIERARCHY_RELATION,
  NODE_KINDS,
  ORIGIN_KINDS,
  RELATION_KINDS,
  VIEW_MODES,
  conceptNodeSchema,
  graphPatchOpSchema,
  graphPatchSchema,
  knowledgeGraphSchema,
  layoutPositionSchema,
  nodeKindSchema,
  originSchema,
  parseKnowledgeGraph,
  propsRecordSchema,
  propsSchema,
  relationEdgeSchema,
  relationKindSchema,
  viewModeSchema,
} from "./schema";

export type {
  ConceptNode,
  GraphPatch,
  GraphPatchOp,
  KnowledgeGraph,
  LayoutPosition,
  NodeKind,
  Origin,
  RelationEdge,
  RelationKind,
  ViewMode,
} from "./schema";

export { diffGraphOps, diffGraphPatches } from "./diff";
export { proposalToPatchOps } from "./proposal";
export type { BuildProposalOptions, BuiltProposalOps, ProposalSelection } from "./proposal";
