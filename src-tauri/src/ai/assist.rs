//! Context-aware node & graph AI actions (`ai_assist`).

use std::collections::{HashMap, HashSet};

use super::merge::{push_warning, would_create_hierarchy_cycle};
use super::parse::{AiGraphResponse, AiProposalEdge, AiProposalNode};
use super::prompt::GRAPH_SCHEMA_RULES;
use crate::db::ids::check_uuid;
use crate::db::jsonutil::check_props;
use crate::db::model::{ConceptNode, KnowledgeGraph, RelationEdge};
use crate::error::AppError;
use crate::limits::{self, char_len};

const MAX_CONTEXT_NODES: usize = 350;
const MAX_CONTEXT_EDGES: usize = 700;
const SHORT_SUMMARY_CHARS: usize = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistAction {
    ExpandNode,
    ExplainNode,
    ExplainRelation,
    FindRelations,
    Simplify,
    Improve,
    SummarizeNode,
}

impl AssistAction {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "expand_node" => Ok(Self::ExpandNode),
            "explain_node" => Ok(Self::ExplainNode),
            "explain_relation" => Ok(Self::ExplainRelation),
            "find_relations" => Ok(Self::FindRelations),
            "simplify" => Ok(Self::Simplify),
            "improve" => Ok(Self::Improve),
            "summarize_node" => Ok(Self::SummarizeNode),
            _ => Err(AppError::validation(format!(
                "unknown assist action '{value}'"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExpandNode => "expand_node",
            Self::ExplainNode => "explain_node",
            Self::ExplainRelation => "explain_relation",
            Self::FindRelations => "find_relations",
            Self::Simplify => "simplify",
            Self::Improve => "improve",
            Self::SummarizeNode => "summarize_node",
        }
    }

    pub fn is_text_action(self) -> bool {
        matches!(
            self,
            Self::ExplainNode | Self::ExplainRelation | Self::SummarizeNode
        )
    }
}

/// Serialize a compact, deterministic representation of existing graph nodes and edges.
pub fn serialize_graph_context(graph: &KnowledgeGraph, focus_node_ids: &[String]) -> String {
    if graph.nodes.is_empty() {
        return "Existing graph is empty (0 nodes, 0 edges).".to_string();
    }

    let focus_set: HashSet<&str> = focus_node_ids.iter().map(String::as_str).collect();
    let mut neighbor_set: HashSet<&str> = HashSet::new();
    for edge in &graph.edges {
        if focus_set.contains(edge.source_node_id.as_str()) {
            neighbor_set.insert(edge.target_node_id.as_str());
        }
        if focus_set.contains(edge.target_node_id.as_str()) {
            neighbor_set.insert(edge.source_node_id.as_str());
        }
    }

    let mut ordered_nodes: Vec<&ConceptNode> = graph.nodes.iter().collect();
    ordered_nodes.sort_by_key(|node| {
        if focus_set.contains(node.id.as_str()) {
            0usize
        } else if neighbor_set.contains(node.id.as_str()) {
            1usize
        } else {
            2usize
        }
    });
    ordered_nodes.truncate(MAX_CONTEXT_NODES);

    let included_ids: HashSet<&str> = ordered_nodes.iter().map(|n| n.id.as_str()).collect();

    let mut out = String::new();
    out.push_str("Existing Graph Nodes (uuid | kind | label | short summary):\n");
    for node in &ordered_nodes {
        let short_summary = node
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let single_line = s.replace('\n', " ");
                if char_len(&single_line) > SHORT_SUMMARY_CHARS {
                    format!(
                        "{}…",
                        single_line
                            .chars()
                            .take(SHORT_SUMMARY_CHARS)
                            .collect::<String>()
                    )
                } else {
                    single_line
                }
            })
            .unwrap_or_else(|| "-".to_string());
        out.push_str(&format!(
            "- {} | {} | {} | {}\n",
            node.id, node.kind, node.label, short_summary
        ));
    }

    out.push_str("\nExisting Graph Edges (edgeUuid: sourceUuid -[relation]-> targetUuid):\n");
    let mut edge_count = 0usize;
    for edge in &graph.edges {
        if edge_count >= MAX_CONTEXT_EDGES {
            break;
        }
        if included_ids.contains(edge.source_node_id.as_str())
            && included_ids.contains(edge.target_node_id.as_str())
        {
            if let Some(lbl) = edge.label.as_deref().filter(|s| !s.trim().is_empty()) {
                out.push_str(&format!(
                    "- {}: {} -[{} ({})]-> {}\n",
                    edge.id, edge.source_node_id, edge.relation, lbl, edge.target_node_id
                ));
            } else {
                out.push_str(&format!(
                    "- {}: {} -[{}]-> {}\n",
                    edge.id, edge.source_node_id, edge.relation, edge.target_node_id
                ));
            }
            edge_count += 1;
        }
    }
    if edge_count == 0 {
        out.push_str("- (none)\n");
    }

    out
}

pub fn build_text_assist_prompt(
    action: AssistAction,
    graph: &KnowledgeGraph,
    node_ids: &[String],
    edge_ids: &[String],
    instruction: Option<&str>,
) -> Result<String, AppError> {
    let node_by_id: HashMap<&str, &ConceptNode> =
        graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let edge_by_id: HashMap<&str, &RelationEdge> =
        graph.edges.iter().map(|e| (e.id.as_str(), e)).collect();

    let extra_instruction = instruction
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\nUser instruction: {s}\n"))
        .unwrap_or_default();

    match action {
        AssistAction::ExplainNode => {
            let target = node_ids
                .iter()
                .find_map(|id| node_by_id.get(id.as_str()).copied())
                .ok_or_else(|| {
                    AppError::validation("explain_node requires a target node in this project")
                })?;
            let context = serialize_graph_context(graph, std::slice::from_ref(&target.id));
            Ok(format!(
                "You are an expert knowledge-graph assistant.\n\
                 Explain the target concept clearly in plain language (2 to 4 concise paragraphs), \
                 highlighting how it fits with its connected concepts in the graph.\n\
                 Return plain text only (no JSON).\n\
                 Target node: {} ({}) — {}\n\
                 Current summary: {}\n\
                 {extra_instruction}\n\
                 {context}",
                target.label,
                target.kind,
                target.id,
                target.summary.as_deref().unwrap_or("(none)")
            ))
        }
        AssistAction::SummarizeNode => {
            let target = node_ids
                .iter()
                .find_map(|id| node_by_id.get(id.as_str()).copied())
                .ok_or_else(|| {
                    AppError::validation("summarize_node requires a target node in this project")
                })?;
            let context = serialize_graph_context(graph, std::slice::from_ref(&target.id));
            Ok(format!(
                "Write a crisp, high-signal summary (2 to 3 sentences, under 600 characters, plain text only, no title or bullet list) \
                 suitable for storing directly on the target node in a visual knowledge graph.\n\
                 Target node: {} ({}) — {}\n\
                 Existing summary: {}\n\
                 {extra_instruction}\n\
                 {context}",
                target.label,
                target.kind,
                target.id,
                target.summary.as_deref().unwrap_or("(none)")
            ))
        }
        AssistAction::ExplainRelation => {
            let (node_a, node_b, existing_rel) = resolve_relation_targets(
                &node_by_id,
                &edge_by_id,
                &graph.edges,
                node_ids,
                edge_ids,
            )?;
            let focus = vec![node_a.id.clone(), node_b.id.clone()];
            let context = serialize_graph_context(graph, &focus);
            let rel_desc = existing_rel
                .map(|r| format!("Existing edge relation: {}", r.relation))
                .unwrap_or_else(|| "No direct edge currently connects them.".to_string());
            Ok(format!(
                "Explain clearly in plain language how and why these two concepts relate in the context of the knowledge graph \
                 (1 to 3 concise paragraphs, plain text only, no JSON).\n\
                 Concept A: {} ({}) — {}\n\
                 Concept B: {} ({}) — {}\n\
                 {rel_desc}\n\
                 {extra_instruction}\n\
                 {context}",
                node_a.label,
                node_a.kind,
                node_a.id,
                node_b.label,
                node_b.kind,
                node_b.id
            ))
        }
        _ => Err(AppError::invariant("not a text assist action")),
    }
}

fn resolve_relation_targets<'a>(
    node_by_id: &HashMap<&'a str, &'a ConceptNode>,
    edge_by_id: &HashMap<&'a str, &'a RelationEdge>,
    all_edges: &'a [RelationEdge],
    node_ids: &[String],
    edge_ids: &[String],
) -> Result<(&'a ConceptNode, &'a ConceptNode, Option<&'a RelationEdge>), AppError> {
    if let Some(edge) = edge_ids
        .iter()
        .find_map(|id| edge_by_id.get(id.as_str()).copied())
    {
        if let (Some(&src), Some(&dst)) = (
            node_by_id.get(edge.source_node_id.as_str()),
            node_by_id.get(edge.target_node_id.as_str()),
        ) {
            return Ok((src, dst, Some(edge)));
        }
    }

    let mut matched_nodes: Vec<&ConceptNode> = Vec::new();
    for id in node_ids {
        if let Some(&node) = node_by_id.get(id.as_str()) {
            if !matched_nodes.iter().any(|n| n.id == node.id) {
                matched_nodes.push(node);
            }
        }
        if matched_nodes.len() == 2 {
            break;
        }
    }
    if matched_nodes.len() == 2 {
        let a = matched_nodes[0];
        let b = matched_nodes[1];
        let between = all_edges.iter().find(|e| {
            (e.source_node_id == a.id && e.target_node_id == b.id)
                || (e.source_node_id == b.id && e.target_node_id == a.id)
        });
        return Ok((a, b, between));
    }

    Err(AppError::validation(
        "explain_relation requires an existing edgeId or two existing nodeIds",
    ))
}

pub fn build_proposal_assist_prompt(
    action: AssistAction,
    graph: &KnowledgeGraph,
    node_ids: &[String],
    instruction: Option<&str>,
) -> Result<String, AppError> {
    let node_by_id: HashMap<&str, &ConceptNode> =
        graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();

    let extra_instruction = instruction
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\nUser instruction: {s}\n"))
        .unwrap_or_default();

    let task_directive = match action {
        AssistAction::ExpandNode => {
            let targets: Vec<&ConceptNode> = node_ids
                .iter()
                .filter_map(|id| node_by_id.get(id.as_str()).copied())
                .collect();
            if targets.is_empty() {
                return Err(AppError::validation(
                    "expand_node requires at least one target node in this project",
                ));
            }
            let names = targets
                .iter()
                .map(|n| format!("{} (UUID: {})", n.label, n.id))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "Task (expand_node): Propose 3 to 8 concrete sub-concepts, examples, or supporting facts expanding on: {names}.\n\
                 Connect new `tmp_*` nodes to the target existing node UUID(s) using `parent_of` (sourceRef = parent UUID, targetRef = new `tmp_*` child) or other fitting relations.\n\
                 Do NOT duplicate concepts already in the graph. Set `removedNodeIds` and `removedEdgeIds` to `[].`"
            )
        }
        AssistAction::FindRelations => {
            if graph.nodes.len() < 2 {
                return Err(AppError::validation(
                    "find_relations requires at least two existing nodes in the graph",
                ));
            }
            let focus_note = if !node_ids.is_empty() {
                format!(
                    "Prioritize missing relationships involving node UUIDs: {}.",
                    node_ids.join(", ")
                )
            } else {
                "Scan across all existing nodes for meaningful missing relationships.".to_string()
            };
            format!(
                "Task (find_relations): Discover meaningful missing relationships between EXISTING nodes in the graph.\n\
                 {focus_note}\n\
                 Set `nodes` to `[]`, `removedNodeIds` to `[]`, and `removedEdgeIds` to `[]`.\n\
                 Every edge `sourceRef` and `targetRef` MUST be an existing node UUID from the list below, and must not duplicate an existing edge."
            )
        }
        AssistAction::Simplify => {
            if graph.nodes.is_empty() {
                return Err(AppError::validation(
                    "simplify requires at least one existing node in the graph",
                ));
            }
            "Task (simplify): Simplify the knowledge graph by removing redundant, duplicate, or low-value noisy nodes and edges.\n\
             Put redundant existing node UUIDs in `removedNodeIds` (at most 30% of existing nodes) and redundant edge UUIDs in `removedEdgeIds`.\n\
             You may optionally propose consolidated replacement `nodes` and connecting `edges` referencing surviving existing node UUIDs."
                .to_string()
        }
        AssistAction::Improve => {
            if graph.nodes.is_empty() {
                return Err(AppError::validation(
                    "improve requires at least one existing node in the graph",
                ));
            }
            "Task (improve): Improve the organization, hierarchy, and connectivity of the knowledge graph.\n\
             Propose missing higher-level grouping concepts, bridging concepts, and `parent_of` or semantic edges linking existing node UUIDs and new `tmp_*` nodes.\n\
             Remember each node can have at most ONE incoming `parent_of` edge and `parent_of` edges must not form cycles.\n\
             Set `removedNodeIds` and `removedEdgeIds` to `[]`."
                .to_string()
        }
        _ => return Err(AppError::invariant("not a proposal assist action")),
    };

    let context = serialize_graph_context(graph, node_ids);
    Ok(format!(
        "{task_directive}\n\n\
         {GRAPH_SCHEMA_RULES}\n\
         {extra_instruction}\n\
         {context}"
    ))
}

/// Sanitize and validate a model-proposed `AiGraphResponse` against the live `KnowledgeGraph`.
pub fn sanitize_assist_proposal(
    action: AssistAction,
    graph: &KnowledgeGraph,
    mut proposal: AiGraphResponse,
) -> (AiGraphResponse, Vec<String>) {
    let mut warnings: Vec<String> = Vec::new();
    let existing_node_ids: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    let existing_edges_by_id: HashMap<&str, &RelationEdge> =
        graph.edges.iter().map(|e| (e.id.as_str(), e)).collect();

    // 1. Handle removals (`simplify` only, capped at 30% of existing nodes)
    let mut clean_removed_nodes: Vec<String> = Vec::new();
    let mut clean_removed_edges: Vec<String> = Vec::new();

    if action == AssistAction::Simplify {
        let max_node_removals = (graph.nodes.len() * 30) / 100;
        let mut seen_nodes = HashSet::new();
        let mut over_cap = 0usize;
        for id in &proposal.removed_node_ids {
            if existing_node_ids.contains(id.as_str()) && seen_nodes.insert(id.clone()) {
                if clean_removed_nodes.len() < max_node_removals {
                    clean_removed_nodes.push(id.clone());
                } else {
                    over_cap += 1;
                }
            }
        }
        if over_cap > 0 {
            push_warning(
                &mut warnings,
                format!(
                    "Capped simplify node removals at 30% of graph ({max_node_removals} node(s)); {over_cap} removal(s) skipped."
                ),
            );
        }

        let removed_node_lookup: HashSet<&str> =
            clean_removed_nodes.iter().map(String::as_str).collect();
        let mut seen_edges = HashSet::new();
        for id in &proposal.removed_edge_ids {
            if let Some(edge) = existing_edges_by_id.get(id.as_str()) {
                if !removed_node_lookup.contains(edge.source_node_id.as_str())
                    && !removed_node_lookup.contains(edge.target_node_id.as_str())
                    && seen_edges.insert(id.clone())
                {
                    clean_removed_edges.push(id.clone());
                }
            }
        }
        clean_removed_edges.truncate(limits::MAX_PROPOSAL_EDGES);
    }

    // 2. Handle proposed new nodes (`find_relations` is strictly edges-only)
    if action == AssistAction::FindRelations {
        proposal.nodes.clear();
    }

    let mut clean_nodes: Vec<AiProposalNode> = Vec::new();
    let mut temp_remap: HashMap<String, String> = HashMap::new();
    for (idx, mut node) in proposal.nodes.into_iter().enumerate() {
        let trimmed = node.label.trim().to_string();
        if trimmed.is_empty() {
            continue;
        }
        if clean_nodes.len() >= limits::MAX_PROPOSAL_NODES {
            push_warning(
                &mut warnings,
                format!("Capped proposed nodes at {}.", limits::MAX_PROPOSAL_NODES),
            );
            break;
        }
        let fresh_temp = format!("tmp_a_{idx}");
        temp_remap.insert(node.temp_id, fresh_temp.clone());
        node.temp_id = fresh_temp;
        node.label = trimmed.chars().take(limits::NODE_LABEL_MAX).collect();
        node.summary = node
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(limits::NODE_SUMMARY_MAX).collect());
        if !limits::NODE_KINDS.contains(&node.kind.as_str()) {
            node.kind = "concept".to_string();
        }
        if check_props(&node.props).is_err()
            || crate::db::jsonutil::contains_credential_key(&serde_json::Value::Object(
                node.props.clone(),
            ))
        {
            node.props = serde_json::Map::new();
        }
        node.source_ids
            .retain(|sid| check_uuid(sid, "sourceId").is_ok());
        node.source_ids.truncate(limits::SOURCE_IDS_PER_ENTITY);
        clean_nodes.push(node);
    }

    let new_temp_ids: HashSet<String> = clean_nodes.iter().map(|n| n.temp_id.clone()).collect();

    // 3. Seed surviving live graph state for edge validation
    let removed_node_set: HashSet<&str> = clean_removed_nodes.iter().map(String::as_str).collect();
    let removed_edge_set: HashSet<&str> = clean_removed_edges.iter().map(String::as_str).collect();

    let surviving_existing_nodes: HashSet<&str> = graph
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .filter(|id| !removed_node_set.contains(id))
        .collect();

    let mut edge_identities: HashSet<(String, String, String)> = HashSet::new();
    let mut parent_of_targets: HashSet<String> = HashSet::new();
    let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();

    for edge in &graph.edges {
        if removed_edge_set.contains(edge.id.as_str())
            || !surviving_existing_nodes.contains(edge.source_node_id.as_str())
            || !surviving_existing_nodes.contains(edge.target_node_id.as_str())
        {
            continue;
        }
        edge_identities.insert((
            edge.source_node_id.clone(),
            edge.target_node_id.clone(),
            edge.relation.clone(),
        ));
        if edge.relation == limits::HIERARCHY_RELATION {
            parent_of_targets.insert(edge.target_node_id.clone());
            children_by_parent
                .entry(edge.source_node_id.clone())
                .or_default()
                .push(edge.target_node_id.clone());
        }
    }

    // 4. Sanitize proposed edges against surviving graph + new nodes
    let mut clean_edges: Vec<AiProposalEdge> = Vec::new();
    let mut dropped_unknown_refs = 0usize;
    let mut demoted_hierarchy = 0usize;

    for mut edge in proposal.edges {
        let Some(source_ref) = resolve_assist_ref(
            &edge.source_ref,
            &temp_remap,
            &new_temp_ids,
            &surviving_existing_nodes,
        ) else {
            dropped_unknown_refs += 1;
            continue;
        };
        let Some(target_ref) = resolve_assist_ref(
            &edge.target_ref,
            &temp_remap,
            &new_temp_ids,
            &surviving_existing_nodes,
        ) else {
            dropped_unknown_refs += 1;
            continue;
        };
        if source_ref == target_ref {
            continue;
        }

        if !limits::RELATION_KINDS.contains(&edge.relation.as_str()) {
            edge.relation = "related_to".to_string();
        }

        if edge_identities.contains(&(
            source_ref.clone(),
            target_ref.clone(),
            edge.relation.clone(),
        )) {
            continue;
        }

        if edge.relation == limits::HIERARCHY_RELATION
            && (parent_of_targets.contains(&target_ref)
                || would_create_hierarchy_cycle(&children_by_parent, &source_ref, &target_ref))
        {
            edge.relation = "related_to".to_string();
            demoted_hierarchy += 1;
        }

        let identity = (
            source_ref.clone(),
            target_ref.clone(),
            edge.relation.clone(),
        );
        if !edge_identities.insert(identity) {
            continue;
        }

        if clean_edges.len() >= limits::MAX_PROPOSAL_EDGES {
            push_warning(
                &mut warnings,
                format!("Capped proposed edges at {}.", limits::MAX_PROPOSAL_EDGES),
            );
            break;
        }

        if edge.relation == limits::HIERARCHY_RELATION {
            parent_of_targets.insert(target_ref.clone());
            children_by_parent
                .entry(source_ref.clone())
                .or_default()
                .push(target_ref.clone());
        }

        edge.temp_id = format!("tmp_ae_{}", clean_edges.len());
        edge.source_ref = source_ref;
        edge.target_ref = target_ref;
        edge.label = edge
            .label
            .as_deref()
            .map(|s| s.chars().take(limits::EDGE_LABEL_MAX).collect());
        edge.weight = edge
            .weight
            .filter(|w| w.is_finite() && (0.0..=1.0).contains(w));
        if check_props(&edge.props).is_err()
            || crate::db::jsonutil::contains_credential_key(&serde_json::Value::Object(
                edge.props.clone(),
            ))
        {
            edge.props = serde_json::Map::new();
        }
        clean_edges.push(edge);
    }

    if dropped_unknown_refs > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Dropped {dropped_unknown_refs} edge(s) referencing unknown or removed node IDs."
            ),
        );
    }
    if demoted_hierarchy > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Demoted {demoted_hierarchy} conflicting 'parent_of' edge(s) to 'related_to' to preserve single-parent acyclic hierarchy."
            ),
        );
    }

    let notes = proposal
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(limits::AI_NOTES_MAX).collect());

    (
        AiGraphResponse {
            nodes: clean_nodes,
            edges: clean_edges,
            removed_node_ids: clean_removed_nodes,
            removed_edge_ids: clean_removed_edges,
            notes,
        },
        warnings,
    )
}

fn resolve_assist_ref(
    raw_ref: &str,
    temp_remap: &HashMap<String, String>,
    new_temp_ids: &HashSet<String>,
    surviving_existing_nodes: &HashSet<&str>,
) -> Option<String> {
    if raw_ref.starts_with("tmp_") {
        let mapped = temp_remap.get(raw_ref)?;
        if new_temp_ids.contains(mapped) {
            Some(mapped.clone())
        } else {
            None
        }
    } else if surviving_existing_nodes.contains(raw_ref) {
        Some(raw_ref.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::parse::parse_model_graph;

    const PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";
    const N1: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
    const N2: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2";
    const N3: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa3";
    const N4: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa4";
    const E1: &str = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1";
    const UNKNOWN_UUID: &str = "99999999-9999-4999-8999-999999999999";

    fn sample_node(id: &str, label: &str) -> ConceptNode {
        ConceptNode {
            id: id.to_string(),
            project_id: PROJECT_ID.to_string(),
            label: label.to_string(),
            summary: Some(format!("{label} summary")),
            kind: "concept".to_string(),
            props: serde_json::Map::new(),
            source_ids: Vec::new(),
            origin: "user".to_string(),
            created_at: "2026-01-01T00:00:00.000Z".to_string(),
            updated_at: "2026-01-01T00:00:00.000Z".to_string(),
        }
    }

    fn sample_graph() -> KnowledgeGraph {
        KnowledgeGraph {
            project_id: PROJECT_ID.to_string(),
            revision: 1,
            nodes: vec![
                sample_node(N1, "Biology"),
                sample_node(N2, "Cell"),
                sample_node(N3, "Nucleus"),
                sample_node(N4, "Mitochondria"),
            ],
            edges: vec![RelationEdge {
                id: E1.to_string(),
                project_id: PROJECT_ID.to_string(),
                source_node_id: N1.to_string(),
                target_node_id: N2.to_string(),
                relation: "parent_of".to_string(),
                label: None,
                weight: None,
                props: serde_json::Map::new(),
                source_ids: Vec::new(),
                origin: "user".to_string(),
                created_at: "2026-01-01T00:00:00.000Z".to_string(),
                updated_at: "2026-01-01T00:00:00.000Z".to_string(),
            }],
            layouts: Vec::new(),
        }
    }

    fn p_edge(temp_id: &str, src: &str, dst: &str, rel: &str) -> AiProposalEdge {
        AiProposalEdge {
            temp_id: temp_id.to_string(),
            source_ref: src.to_string(),
            target_ref: dst.to_string(),
            relation: rel.to_string(),
            label: None,
            weight: None,
            props: serde_json::Map::new(),
        }
    }

    #[test]
    fn sanitize_drops_unknown_uuids_duplicate_edges_clears_removals_and_demotes_parent_conflicts() {
        let graph = sample_graph();
        let raw = AiGraphResponse {
            nodes: vec![AiProposalNode {
                temp_id: "tmp_ribosome".to_string(),
                label: "Ribosome".to_string(),
                summary: Some("Protein synthesis".to_string()),
                kind: "concept".to_string(),
                props: serde_json::Map::new(),
                source_ids: Vec::new(),
            }],
            edges: vec![
                // Valid new child under N2
                p_edge("tmp_e1", N2, "tmp_ribosome", "parent_of"),
                // Duplicate of existing E1 (N1 -parent_of-> N2) -> must drop
                p_edge("tmp_e2", N1, N2, "parent_of"),
                // Conflicting second parent on N2 (N3 -parent_of-> N2) -> must demote to related_to
                p_edge("tmp_e3", N3, N2, "parent_of"),
                // Cycle attempt (N2 -parent_of-> N1, since N1 is already parent_of N2) -> demote to related_to
                p_edge("tmp_e4", N2, N1, "parent_of"),
                // Unknown UUID -> must drop
                p_edge("tmp_e5", N1, UNKNOWN_UUID, "related_to"),
            ],
            // Non-simplify action -> removals must be cleared!
            removed_node_ids: vec![N4.to_string()],
            removed_edge_ids: vec![E1.to_string()],
            notes: None,
        };

        let (clean, warnings) = sanitize_assist_proposal(AssistAction::ExpandNode, &graph, raw);
        assert!(clean.removed_node_ids.is_empty());
        assert!(clean.removed_edge_ids.is_empty());
        assert_eq!(clean.nodes.len(), 1);
        assert_eq!(clean.edges.len(), 3);

        // First edge stays parent_of
        assert_eq!(clean.edges[0].relation, "parent_of");
        // Second and third edges demoted to related_to
        assert_eq!(clean.edges[1].relation, "related_to");
        assert_eq!(clean.edges[2].relation, "related_to");
        assert!(warnings.len() >= 2);

        let serialized = serde_json::to_string(&clean).unwrap();
        parse_model_graph(&serialized).expect("valid sanitized AiGraphResponse");
    }

    #[test]
    fn simplify_caps_removals_at_thirty_percent() {
        let graph = sample_graph(); // 4 nodes -> 30% floor is 1 node
        let raw = AiGraphResponse {
            nodes: Vec::new(),
            edges: Vec::new(),
            removed_node_ids: vec![N2.to_string(), N3.to_string(), N4.to_string()],
            removed_edge_ids: Vec::new(),
            notes: None,
        };
        let (clean, warnings) = sanitize_assist_proposal(AssistAction::Simplify, &graph, raw);
        assert_eq!(clean.removed_node_ids.len(), 1);
        assert_eq!(clean.removed_node_ids[0], N2);
        assert!(!warnings.is_empty());
    }
}
