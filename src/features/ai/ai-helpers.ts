import type { AiGraphResponse } from "@/contracts/ai";
import type { AssistAction, ResultProviderId } from "@/contracts/assist";
import type { KnowledgeGraph, NodeKind, RelationKind, Source } from "@/domain";

export const PROVIDER_LABELS: Record<ResultProviderId, string> = {
  local: "Instant Local",
  nim: "NVIDIA NIM",
  gemini: "Google Gemini",
};

export const NODE_KIND_LABELS: Record<NodeKind, string> = {
  concept: "Concept",
  fact: "Fact",
  person: "Person",
  event: "Event",
};

export const RELATION_KIND_LABELS: Record<RelationKind, string> = {
  related_to: "related to",
  parent_of: "parent of",
  supports: "supports",
  contradicts: "contradicts",
  example_of: "example of",
  derived_from: "derived from",
};

export const ASSIST_ACTION_LABELS: Record<AssistAction, string> = {
  expand_node: "Concept Expansion",
  explain_node: "Concept Explanation",
  summarize_node: "Node Summary",
  explain_relation: "Connection Analysis",
  find_relations: "Missing Connections",
  simplify: "Graph Simplification",
  improve: "Structure Improvement",
};

export type ResolvedEndpoint = {
  label: string;
  origin: "proposed" | "existing" | "missing";
};

/**
 * Resolve a proposal edge endpoint (`tempId` or existing UUID) across
 * both `proposal.nodes` and `currentGraph.nodes`.
 */
export function resolveProposalEndpoint(
  ref: string,
  proposal: AiGraphResponse,
  currentGraph: KnowledgeGraph,
): ResolvedEndpoint {
  const proposed = proposal.nodes.find((n) => n.tempId === ref);
  if (proposed) {
    return { label: proposed.label, origin: "proposed" };
  }
  const existing = currentGraph.nodes.find((n) => n.id === ref);
  if (existing) {
    return { label: existing.label, origin: "existing" };
  }
  return { label: ref, origin: "missing" };
}

/** Format `relation` and optional `edgeLabel` for display inside `—[...]→`. */
export function formatEdgeRelationTag(
  relation: RelationKind,
  edgeLabel: string | null | undefined,
): string {
  const base = RELATION_KIND_LABELS[relation];
  const trimmed = edgeLabel?.trim() ?? "";
  if (!trimmed || trimmed.toLowerCase() === base.toLowerCase()) {
    return base;
  }
  return `${base} / ${trimmed}`;
}

/** Human-readable description of an existing edge queued for removal. */
export function describeExistingEdge(edgeId: string, graph: KnowledgeGraph): string {
  const edge = graph.edges.find((e) => e.id === edgeId);
  if (!edge) {
    return `Connection (${edgeId.slice(0, 8)})`;
  }
  const sourceLabel =
    graph.nodes.find((n) => n.id === edge.sourceNodeId)?.label ?? "Unknown";
  const targetLabel =
    graph.nodes.find((n) => n.id === edge.targetNodeId)?.label ?? "Unknown";
  const tag = formatEdgeRelationTag(edge.relation, edge.label);
  return `${sourceLabel} —[${tag}]→ ${targetLabel}`;
}

/** Format provenance badge label for a proposed node's `sourceIds`. */
export function formatProvenanceLabel(
  sourceIds: readonly string[],
  sources: readonly Source[],
): string | null {
  if (sourceIds.length === 0) {
    return null;
  }
  if (sourceIds.length === 1) {
    const firstId = sourceIds[0];
    const found = sources.find((s) => s.id === firstId);
    if (found) {
      return found.title.length > 28 ? `${found.title.slice(0, 26)}…` : found.title;
    }
    return "1 source";
  }
  return `${sourceIds.length} sources`;
}

/** Detect errors caused by missing or invalid AI provider API keys. */
export function isAiKeyError(message: string | null | undefined): boolean {
  if (!message) {
    return false;
  }
  return /api[\s_-]*key|keychain|credential|unconfigured|not configured|no provider|missing key|401|403/i.test(
    message,
  );
}
