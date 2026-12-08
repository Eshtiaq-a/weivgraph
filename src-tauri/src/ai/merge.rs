//! Merge partial `AiGraphResponse` proposals across chunks and sources.

use std::collections::{HashMap, HashSet};

use super::parse::{AiGraphResponse, AiProposalEdge, AiProposalNode};
use crate::db::ids::check_uuid;
use crate::db::jsonutil::check_props;
use crate::limits::{self, char_len};

#[derive(Debug, Clone)]
pub struct PartialProposal {
    pub proposal: AiGraphResponse,
    pub source_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MergedProposal {
    pub proposal: AiGraphResponse,
    pub warnings: Vec<String>,
}

pub fn merge_proposals(partials: Vec<PartialProposal>) -> MergedProposal {
    let mut warnings: Vec<String> = Vec::new();
    let mut canonical_nodes: Vec<AiProposalNode> = Vec::new();
    let mut label_to_index: HashMap<String, usize> = HashMap::new();
    let mut chunk_temp_to_canonical: HashMap<(usize, String), String> = HashMap::new();
    let mut notes_lines: Vec<String> = Vec::new();

    for (chunk_idx, partial) in partials.iter().enumerate() {
        if let Some(notes) = partial
            .proposal
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !notes_lines.iter().any(|existing| existing == notes) {
                notes_lines.push(notes.to_string());
            }
        }

        for (node_idx, node) in partial.proposal.nodes.iter().enumerate() {
            let trimmed_label = node.label.trim();
            if trimmed_label.is_empty() {
                continue;
            }
            let norm_key = normalize_label_key(trimmed_label);
            let mut node_sources =
                collect_valid_source_ids(&node.source_ids, partial.source_id.as_deref());

            if let Some(&existing_idx) = label_to_index.get(&norm_key) {
                let existing = &mut canonical_nodes[existing_idx];
                chunk_temp_to_canonical
                    .insert((chunk_idx, node.temp_id.clone()), existing.temp_id.clone());
                merge_source_ids(&mut existing.source_ids, &mut node_sources);
                if is_richer_summary(node.summary.as_deref(), existing.summary.as_deref()) {
                    existing.summary = clip_summary(node.summary.as_deref());
                }
                merge_props(&mut existing.props, &node.props);
            } else {
                let canonical_temp_id = format!("tmp_c{chunk_idx}_{node_idx}");
                chunk_temp_to_canonical
                    .insert((chunk_idx, node.temp_id.clone()), canonical_temp_id.clone());
                let label: String = trimmed_label.chars().take(limits::NODE_LABEL_MAX).collect();
                let kind = if limits::NODE_KINDS.contains(&node.kind.as_str()) {
                    node.kind.clone()
                } else {
                    "concept".to_string()
                };
                let props = if check_props(&node.props).is_ok()
                    && !crate::db::jsonutil::contains_credential_key(&serde_json::Value::Object(
                        node.props.clone(),
                    )) {
                    node.props.clone()
                } else {
                    serde_json::Map::new()
                };
                label_to_index.insert(norm_key, canonical_nodes.len());
                canonical_nodes.push(AiProposalNode {
                    temp_id: canonical_temp_id,
                    label,
                    summary: clip_summary(node.summary.as_deref()),
                    kind,
                    props,
                    source_ids: node_sources,
                });
            }
        }
    }

    if canonical_nodes.len() > limits::MAX_PROPOSAL_NODES {
        let total = canonical_nodes.len();
        canonical_nodes.truncate(limits::MAX_PROPOSAL_NODES);
        push_warning(
            &mut warnings,
            format!(
                "Merged proposal had {total} concepts; capped at {} nodes.",
                limits::MAX_PROPOSAL_NODES
            ),
        );
    }

    let surviving_temp_ids: HashSet<String> =
        canonical_nodes.iter().map(|n| n.temp_id.clone()).collect();

    let mut canonical_edges: Vec<AiProposalEdge> = Vec::new();
    let mut edge_identities: HashSet<(String, String, String)> = HashSet::new();
    let mut parent_of_targets: HashSet<String> = HashSet::new();
    let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();
    let mut demoted_count = 0usize;
    let mut truncated_edges = 0usize;

    for (chunk_idx, partial) in partials.iter().enumerate() {
        for edge in &partial.proposal.edges {
            let Some(source_ref) = resolve_chunk_ref(
                chunk_idx,
                &edge.source_ref,
                &chunk_temp_to_canonical,
                &surviving_temp_ids,
            ) else {
                continue;
            };
            let Some(target_ref) = resolve_chunk_ref(
                chunk_idx,
                &edge.target_ref,
                &chunk_temp_to_canonical,
                &surviving_temp_ids,
            ) else {
                continue;
            };
            if source_ref == target_ref {
                continue;
            }

            let mut relation = if limits::RELATION_KINDS.contains(&edge.relation.as_str()) {
                edge.relation.clone()
            } else {
                "related_to".to_string()
            };

            if edge_identities.contains(&(source_ref.clone(), target_ref.clone(), relation.clone()))
            {
                continue;
            }

            if edge_identities.contains(&(source_ref.clone(), target_ref.clone(), relation.clone()))
            {
                continue;
            }

            if relation == limits::HIERARCHY_RELATION
                && (parent_of_targets.contains(&target_ref)
                    || would_create_hierarchy_cycle(&children_by_parent, &source_ref, &target_ref))
            {
                relation = "related_to".to_string();
                demoted_count += 1;
            }

            let identity = (source_ref.clone(), target_ref.clone(), relation.clone());
            if !edge_identities.insert(identity) {
                continue;
            }

            if canonical_edges.len() >= limits::MAX_PROPOSAL_EDGES {
                truncated_edges += 1;
                continue;
            }

            if relation == limits::HIERARCHY_RELATION {
                parent_of_targets.insert(target_ref.clone());
                children_by_parent
                    .entry(source_ref.clone())
                    .or_default()
                    .push(target_ref.clone());
            }

            let temp_id = format!("tmp_e_{}", canonical_edges.len());
            let label = edge
                .label
                .as_deref()
                .map(|s| s.chars().take(limits::EDGE_LABEL_MAX).collect::<String>());
            let weight = edge
                .weight
                .filter(|w| w.is_finite() && (0.0..=1.0).contains(w));
            let props = if check_props(&edge.props).is_ok()
                && !crate::db::jsonutil::contains_credential_key(&serde_json::Value::Object(
                    edge.props.clone(),
                )) {
                edge.props.clone()
            } else {
                serde_json::Map::new()
            };

            canonical_edges.push(AiProposalEdge {
                temp_id,
                source_ref,
                target_ref,
                relation,
                label,
                weight,
                props,
            });
        }
    }

    if demoted_count > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Demoted {demoted_count} conflicting 'parent_of' edge(s) to 'related_to' to preserve single-parent acyclic hierarchy."
            ),
        );
    }
    if truncated_edges > 0 {
        push_warning(
            &mut warnings,
            format!(
                "Capped proposed relationships at {} edges ({truncated_edges} omitted).",
                limits::MAX_PROPOSAL_EDGES
            ),
        );
    }

    let notes = if notes_lines.is_empty() {
        None
    } else {
        let joined = notes_lines.join("\n");
        Some(joined.chars().take(limits::AI_NOTES_MAX).collect())
    };

    MergedProposal {
        proposal: AiGraphResponse {
            nodes: canonical_nodes,
            edges: canonical_edges,
            removed_node_ids: Vec::new(),
            removed_edge_ids: Vec::new(),
            notes,
        },
        warnings,
    }
}

pub(crate) fn normalize_label_key(label: &str) -> String {
    label.trim().to_lowercase()
}

pub(crate) fn would_create_hierarchy_cycle(
    children_by_parent: &HashMap<String, Vec<String>>,
    parent_id: &str,
    child_id: &str,
) -> bool {
    if parent_id == child_id {
        return true;
    }
    let mut stack = vec![child_id];
    let mut seen = HashSet::new();
    while let Some(curr) = stack.pop() {
        if curr == parent_id {
            return true;
        }
        if !seen.insert(curr) {
            continue;
        }
        if let Some(children) = children_by_parent.get(curr) {
            for kid in children {
                stack.push(kid.as_str());
            }
        }
    }
    false
}

pub(crate) fn push_warning(warnings: &mut Vec<String>, message: String) {
    if warnings.len() >= limits::MAX_WARNINGS {
        return;
    }
    let clipped: String = message.chars().take(limits::WARNING_MAX).collect();
    warnings.push(clipped);
}

fn resolve_chunk_ref(
    chunk_idx: usize,
    raw_ref: &str,
    chunk_temp_to_canonical: &HashMap<(usize, String), String>,
    surviving_temp_ids: &HashSet<String>,
) -> Option<String> {
    if raw_ref.starts_with("tmp_") {
        let mapped = chunk_temp_to_canonical.get(&(chunk_idx, raw_ref.to_string()))?;
        if surviving_temp_ids.contains(mapped) {
            Some(mapped.clone())
        } else {
            None
        }
    } else {
        None
    }
}

fn collect_valid_source_ids(existing: &[String], origin_source_id: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(origin) = origin_source_id {
        if check_uuid(origin, "sourceId").is_ok() {
            out.push(origin.to_string());
        }
    }
    for id in existing {
        if out.len() >= limits::SOURCE_IDS_PER_ENTITY {
            break;
        }
        if check_uuid(id, "sourceId").is_ok() && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

fn merge_source_ids(target: &mut Vec<String>, incoming: &mut Vec<String>) {
    for id in incoming.drain(..) {
        if target.len() >= limits::SOURCE_IDS_PER_ENTITY {
            break;
        }
        if !target.contains(&id) {
            target.push(id);
        }
    }
}

fn is_richer_summary(candidate: Option<&str>, existing: Option<&str>) -> bool {
    let cand_len = candidate.map(|s| char_len(s.trim())).unwrap_or(0);
    let exist_len = existing.map(|s| char_len(s.trim())).unwrap_or(0);
    cand_len > exist_len
}

fn clip_summary(summary: Option<&str>) -> Option<String> {
    let s = summary?;
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(limits::NODE_SUMMARY_MAX).collect())
    }
}

fn merge_props(
    target: &mut serde_json::Map<String, serde_json::Value>,
    incoming: &serde_json::Map<String, serde_json::Value>,
) {
    for (k, v) in incoming {
        if target.len() >= limits::PROPS_KEYS_MAX {
            break;
        }
        if !target.contains_key(k) {
            let mut candidate = target.clone();
            candidate.insert(k.clone(), v.clone());
            if check_props(&candidate).is_ok() {
                *target = candidate;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::parse::parse_model_graph;

    fn node(temp_id: &str, label: &str, summary: Option<&str>) -> AiProposalNode {
        AiProposalNode {
            temp_id: temp_id.to_string(),
            label: label.to_string(),
            summary: summary.map(ToString::to_string),
            kind: "concept".to_string(),
            props: serde_json::Map::new(),
            source_ids: Vec::new(),
        }
    }

    fn edge(temp_id: &str, src: &str, dst: &str, rel: &str) -> AiProposalEdge {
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
    fn dedupes_labels_merges_source_ids_keeps_richer_summary_and_demotes_parent_conflicts() {
        let s1 = "11111111-1111-4111-8111-111111111111";
        let s2 = "22222222-2222-4222-8222-222222222222";

        let p1 = PartialProposal {
            source_id: Some(s1.to_string()),
            proposal: AiGraphResponse {
                nodes: vec![
                    node("tmp_1", "Photosynthesis", Some("Short.")),
                    node("tmp_2", "Chlorophyll", Some("Pigment in chloroplasts.")),
                ],
                edges: vec![edge("tmp_e1", "tmp_1", "tmp_2", "parent_of")],
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: Some("Chunk 1".to_string()),
            },
        };

        let p2 = PartialProposal {
            source_id: Some(s2.to_string()),
            proposal: AiGraphResponse {
                nodes: vec![
                    node(
                        "tmp_1",
                        "  photosynthesis ",
                        Some("Converts light energy into chemical energy."),
                    ),
                    node("tmp_2", "Chloroplasts", None),
                    node("tmp_3", "chlorophyll", None),
                ],
                edges: vec![
                    // Second parent for Chlorophyll -> must demote to related_to
                    edge("tmp_e1", "tmp_2", "tmp_3", "parent_of"),
                    // Cycle attempt: Chlorophyll -> Photosynthesis -> must demote to related_to
                    edge("tmp_e2", "tmp_3", "tmp_1", "parent_of"),
                    // Self-edge after dedupe if someone linked photosynthesis -> photosynthesis
                ],
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: Some("Chunk 2".to_string()),
            },
        };

        let merged = merge_proposals(vec![p1, p2]);
        assert_eq!(merged.proposal.nodes.len(), 3);

        let photo = merged
            .proposal
            .nodes
            .iter()
            .find(|n| n.label == "Photosynthesis")
            .unwrap();
        assert_eq!(
            photo.summary.as_deref(),
            Some("Converts light energy into chemical energy.")
        );
        assert_eq!(photo.source_ids, vec![s1.to_string(), s2.to_string()]);

        let chloro = merged
            .proposal
            .nodes
            .iter()
            .find(|n| n.label == "Chlorophyll")
            .unwrap();
        assert_eq!(chloro.source_ids, vec![s1.to_string(), s2.to_string()]);

        let parent_edges: Vec<_> = merged
            .proposal
            .edges
            .iter()
            .filter(|e| e.relation == "parent_of")
            .collect();
        assert_eq!(parent_edges.len(), 1);
        assert_eq!(merged.proposal.edges.len(), 3);
        assert!(!merged.warnings.is_empty());

        // Merged JSON must pass strict model graph validator
        let serialized = serde_json::to_string(&merged.proposal).unwrap();
        parse_model_graph(&serialized).expect("valid merged AiGraphResponse");
    }
}
