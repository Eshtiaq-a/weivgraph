//! Fast, 100% offline, deterministic Knowledge Graph extraction and local assist engine.
//! Requires zero API keys, zero network access, and finishes in milliseconds.

use std::collections::{HashMap, HashSet};

use serde_json::Map;

use crate::db::model::KnowledgeGraph;
use crate::error::AppError;
use crate::limits;

use super::assist::{sanitize_assist_proposal, AssistAction};
use super::merge::{merge_proposals, normalize_label_key, PartialProposal};
use super::parse::{AiGraphResponse, AiProposalEdge, AiProposalNode};

pub const LOCAL_PROVIDER_ID: &str = "local";
pub const LOCAL_MODEL_ID: &str = "weivgraph-local-v1";

const MAX_NODES_PER_SEGMENT: usize = 48;
const MAX_LOCAL_CROSS_EDGES: usize = 16;

#[derive(Debug, Clone)]
pub struct LocalSegment {
    pub source_id: Option<String>,
    pub title: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct LocalAssistOutput {
    pub text: Option<String>,
    pub proposal: Option<AiGraphResponse>,
    pub warnings: Vec<String>,
}

/// Deterministically convert one or more text/Markdown/PDF/OCR segments into a
/// validated, deduplicated `AiGraphResponse` proposal with `sourceIds` provenance.
pub fn generate_local_graph(
    segments: &[LocalSegment],
    focus: Option<&str>,
) -> Result<(AiGraphResponse, Vec<String>), AppError> {
    let mut partials: Vec<PartialProposal> = Vec::new();
    let focus_terms: HashSet<String> = focus.map(significant_tokens).unwrap_or_default();

    for segment in segments {
        let trimmed = segment.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let proposal = build_segment_graph(trimmed, segment.title.as_deref(), &focus_terms);
        if !proposal.nodes.is_empty() {
            partials.push(PartialProposal {
                source_id: segment.source_id.clone(),
                proposal,
            });
        }
    }

    if partials.is_empty() {
        return Err(AppError::validation(
            "Could not extract any concepts from the provided input.",
        ));
    }

    let merged = merge_proposals(partials);
    if merged.proposal.nodes.is_empty() {
        return Err(AppError::validation(
            "Could not extract any concepts from the provided input.",
        ));
    }
    Ok((merged.proposal, merged.warnings))
}

/// Run any of the 7 AI Assist actions locally on an existing graph (zero API calls).
pub fn run_local_assist(
    action: AssistAction,
    graph: &KnowledgeGraph,
    node_ids: &[String],
    edge_ids: &[String],
) -> Result<LocalAssistOutput, AppError> {
    match action {
        AssistAction::ExplainNode => {
            let node_id = node_ids
                .first()
                .ok_or_else(|| AppError::validation("Select a node to explain"))?;
            let node = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .ok_or_else(|| AppError::not_found("Selected node was not found"))?;
            let parents: Vec<&str> = graph
                .edges
                .iter()
                .filter(|e| e.target_node_id == node.id && e.relation == limits::HIERARCHY_RELATION)
                .filter_map(|e| graph.nodes.iter().find(|n| n.id == e.source_node_id))
                .map(|n| n.label.as_str())
                .collect();
            let children: Vec<&str> = graph
                .edges
                .iter()
                .filter(|e| e.source_node_id == node.id && e.relation == limits::HIERARCHY_RELATION)
                .filter_map(|e| graph.nodes.iter().find(|n| n.id == e.target_node_id))
                .map(|n| n.label.as_str())
                .collect();
            let related: Vec<&str> = graph
                .edges
                .iter()
                .filter(|e| {
                    e.relation != limits::HIERARCHY_RELATION
                        && (e.source_node_id == node.id || e.target_node_id == node.id)
                })
                .filter_map(|e| {
                    let other_id = if e.source_node_id == node.id {
                        &e.target_node_id
                    } else {
                        &e.source_node_id
                    };
                    graph.nodes.iter().find(|n| n.id == *other_id)
                })
                .map(|n| n.label.as_str())
                .collect();

            let mut lines = vec![format!("{} ({})", node.label, node.kind)];
            if let Some(summary) = node
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                lines.push(summary.to_string());
            }
            if !parents.is_empty() {
                lines.push(format!("Part of: {}.", parents.join(", ")));
            }
            if !children.is_empty() {
                lines.push(format!("Breaks down into: {}.", children.join(", ")));
            }
            if !related.is_empty() {
                lines.push(format!("Connected to: {}.", related.join(", ")));
            }
            if parents.is_empty() && children.is_empty() && related.is_empty() {
                lines.push("This concept is currently standalone. Use 'Find Missing Connections' or drag a handle to link it.".to_string());
            }
            Ok(LocalAssistOutput {
                text: Some(lines.join("\n\n")),
                proposal: None,
                warnings: Vec::new(),
            })
        }
        AssistAction::SummarizeNode => {
            let node_id = node_ids
                .first()
                .ok_or_else(|| AppError::validation("Select a node to summarize"))?;
            let node = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .ok_or_else(|| AppError::not_found("Selected node was not found"))?;
            let children: Vec<&str> = graph
                .edges
                .iter()
                .filter(|e| e.source_node_id == node.id)
                .filter_map(|e| graph.nodes.iter().find(|n| n.id == e.target_node_id))
                .map(|n| n.label.as_str())
                .take(6)
                .collect();
            let base = node
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| first_sentence(s, 220))
                .unwrap_or_else(|| format!("Key {} in this workspace.", node.kind));
            let text = if children.is_empty() {
                base
            } else {
                format!("{base} Connects to: {}.", children.join(", "))
            };
            Ok(LocalAssistOutput {
                text: Some(text.chars().take(limits::NODE_SUMMARY_MAX).collect()),
                proposal: None,
                warnings: Vec::new(),
            })
        }
        AssistAction::ExplainRelation => {
            let (src_label, dst_label, rel_label) = if let Some(edge_id) = edge_ids.first() {
                let edge = graph
                    .edges
                    .iter()
                    .find(|e| e.id == *edge_id)
                    .ok_or_else(|| AppError::not_found("Selected link was not found"))?;
                let src = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.source_node_id)
                    .map(|n| n.label.as_str())
                    .unwrap_or("Source");
                let dst = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.target_node_id)
                    .map(|n| n.label.as_str())
                    .unwrap_or("Target");
                let rel = edge.label.as_deref().unwrap_or(edge.relation.as_str());
                (src.to_string(), dst.to_string(), rel.to_string())
            } else if node_ids.len() >= 2 {
                let src = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == node_ids[0])
                    .ok_or_else(|| AppError::not_found("First selected node not found"))?;
                let dst = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == node_ids[1])
                    .ok_or_else(|| AppError::not_found("Second selected node not found"))?;
                let direct = graph.edges.iter().find(|e| {
                    (e.source_node_id == src.id && e.target_node_id == dst.id)
                        || (e.source_node_id == dst.id && e.target_node_id == src.id)
                });
                let rel = direct
                    .map(|e| e.label.as_deref().unwrap_or(e.relation.as_str()))
                    .unwrap_or("not directly linked");
                (src.label.clone(), dst.label.clone(), rel.to_string())
            } else {
                return Err(AppError::validation(
                    "Select a link or two nodes to explain their connection",
                ));
            };

            let shared_note = format!(
                "\"{src_label}\" relates to \"{dst_label}\" via [{rel_label}]. Switch to Cloud AI in Settings if you want a deep conceptual narrative."
            );
            Ok(LocalAssistOutput {
                text: Some(shared_note),
                proposal: None,
                warnings: Vec::new(),
            })
        }
        AssistAction::FindRelations => {
            if graph.nodes.len() < 2 {
                return Err(AppError::validation(
                    "Add at least 2 nodes to find missing connections",
                ));
            }
            let tokens: Vec<HashSet<String>> = graph
                .nodes
                .iter()
                .map(|n| {
                    let mut combined = n.label.clone();
                    if let Some(s) = &n.summary {
                        combined.push(' ');
                        combined.push_str(s);
                    }
                    significant_tokens(&combined)
                })
                .collect();

            let mut scored: Vec<(f64, usize, usize, String)> = Vec::new();
            for i in 0..graph.nodes.len() {
                for j in (i + 1)..graph.nodes.len() {
                    let overlap: Vec<&String> = tokens[i].intersection(&tokens[j]).collect();
                    if overlap.is_empty() {
                        continue;
                    }
                    let union = tokens[i].union(&tokens[j]).count().max(1);
                    let score = overlap.len() as f64 / union as f64;
                    if overlap.len() >= 2 || score >= 0.25 {
                        let shared_label = overlap
                            .iter()
                            .take(2)
                            .map(|s| s.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        scored.push((score, i, j, shared_label));
                    }
                }
            }
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

            let edges: Vec<AiProposalEdge> = scored
                .into_iter()
                .take(12)
                .enumerate()
                .map(|(idx, (_, i, j, shared))| AiProposalEdge {
                    temp_id: format!("tmp_le_{idx}"),
                    source_ref: graph.nodes[i].id.clone(),
                    target_ref: graph.nodes[j].id.clone(),
                    relation: "related_to".to_string(),
                    label: Some(shared),
                    weight: Some(0.6),
                    props: Map::new(),
                })
                .collect();

            let raw = AiGraphResponse {
                nodes: Vec::new(),
                edges,
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: Some("Proposed connections based on shared terms across nodes.".to_string()),
            };
            let (clean, warnings) = sanitize_assist_proposal(action, graph, raw);
            if clean.edges.is_empty() {
                return Err(AppError::validation(
                    "No new shared-term connections found locally. Try Cloud AI for semantic links.",
                ));
            }
            Ok(LocalAssistOutput {
                text: None,
                proposal: Some(clean),
                warnings,
            })
        }
        AssistAction::Simplify => {
            if graph.nodes.len() < 2 {
                return Err(AppError::validation("Graph has too few nodes to simplify"));
            }
            let mut seen_labels: HashMap<String, String> = HashMap::new();
            let mut removed_node_ids: Vec<String> = Vec::new();
            for node in &graph.nodes {
                let key = normalize_label_key(&node.label);
                if let std::collections::hash_map::Entry::Vacant(entry) = seen_labels.entry(key) {
                    entry.insert(node.id.clone());
                } else {
                    removed_node_ids.push(node.id.clone());
                }
            }
            if removed_node_ids.is_empty() {
                return Err(AppError::validation(
                    "No duplicate concepts found locally. Graph is already clean.",
                ));
            }
            let raw = AiGraphResponse {
                nodes: Vec::new(),
                edges: Vec::new(),
                removed_node_ids,
                removed_edge_ids: Vec::new(),
                notes: Some("Removed duplicate concept labels locally.".to_string()),
            };
            let (clean, warnings) = sanitize_assist_proposal(action, graph, raw);
            Ok(LocalAssistOutput {
                text: None,
                proposal: Some(clean),
                warnings,
            })
        }
        AssistAction::Improve => {
            if graph.nodes.len() < 2 {
                return Err(AppError::validation(
                    "Add at least 2 nodes to improve structure",
                ));
            }
            let mut degree: HashMap<&str, usize> = HashMap::new();
            for e in &graph.edges {
                *degree.entry(e.source_node_id.as_str()).or_insert(0) += 1;
                *degree.entry(e.target_node_id.as_str()).or_insert(0) += 1;
            }
            let hub = graph
                .nodes
                .iter()
                .max_by_key(|n| degree.get(n.id.as_str()).copied().unwrap_or(0))
                .expect("checked len >= 2");

            let orphans: Vec<&str> = graph
                .nodes
                .iter()
                .filter(|n| n.id != hub.id && degree.get(n.id.as_str()).copied().unwrap_or(0) == 0)
                .map(|n| n.id.as_str())
                .collect();

            if orphans.is_empty() {
                return Err(AppError::validation(
                    "All nodes are already connected. Try 'Find Missing Connections' or Cloud AI.",
                ));
            }

            let edges: Vec<AiProposalEdge> = orphans
                .into_iter()
                .enumerate()
                .map(|(idx, orphan_id)| AiProposalEdge {
                    temp_id: format!("tmp_imp_{idx}"),
                    source_ref: hub.id.clone(),
                    target_ref: orphan_id.to_string(),
                    relation: limits::HIERARCHY_RELATION.to_string(),
                    label: None,
                    weight: Some(0.5),
                    props: Map::new(),
                })
                .collect();

            let raw = AiGraphResponse {
                nodes: Vec::new(),
                edges,
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: Some(format!(
                    "Connected standalone concepts under primary hub \"{}\".",
                    hub.label
                )),
            };
            let (clean, warnings) = sanitize_assist_proposal(action, graph, raw);
            Ok(LocalAssistOutput {
                text: None,
                proposal: Some(clean),
                warnings,
            })
        }
        AssistAction::ExpandNode => {
            let node_id = node_ids
                .first()
                .ok_or_else(|| AppError::validation("Select a node to expand"))?;
            let node = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .ok_or_else(|| AppError::not_found("Selected node was not found"))?;
            let summary = node.summary.as_deref().unwrap_or("").trim();
            if summary.is_empty() {
                return Err(AppError::validation(
                    "Add a description to this node to split it locally, or switch to Cloud AI to generate new sub-concepts.",
                ));
            }
            let clauses = split_clauses(summary);
            if clauses.is_empty() {
                return Err(AppError::validation(
                    "No sub-clauses found in description to expand locally. Switch to Cloud AI for creative expansion.",
                ));
            }
            let mut nodes = Vec::new();
            let mut edges = Vec::new();
            for (idx, clause) in clauses.into_iter().take(6).enumerate() {
                let (label, detail) = extract_label_and_summary(&clause);
                if normalize_label_key(&label) == normalize_label_key(&node.label) {
                    continue;
                }
                let tid = format!("tmp_exp_{idx}");
                nodes.push(AiProposalNode {
                    temp_id: tid.clone(),
                    label,
                    summary: detail,
                    kind: classify_kind(&clause).to_string(),
                    props: Map::new(),
                    source_ids: node.source_ids.clone(),
                });
                edges.push(AiProposalEdge {
                    temp_id: format!("tmp_expe_{idx}"),
                    source_ref: node.id.clone(),
                    target_ref: tid,
                    relation: limits::HIERARCHY_RELATION.to_string(),
                    label: None,
                    weight: Some(0.8),
                    props: Map::new(),
                });
            }
            if nodes.is_empty() {
                return Err(AppError::validation(
                    "Could not extract new sub-concepts locally. Switch to Cloud AI to expand creatively.",
                ));
            }
            let raw = AiGraphResponse {
                nodes,
                edges,
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: Some(format!(
                    "Split \"{}\" description into child concepts.",
                    node.label
                )),
            };
            let (clean, warnings) = sanitize_assist_proposal(action, graph, raw);
            Ok(LocalAssistOutput {
                text: None,
                proposal: Some(clean),
                warnings,
            })
        }
    }
}

fn build_segment_graph(
    text: &str,
    title_hint: Option<&str>,
    focus_terms: &HashSet<String>,
) -> AiGraphResponse {
    let mut nodes: Vec<AiProposalNode> = Vec::new();
    let mut edges: Vec<AiProposalEdge> = Vec::new();
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    let mut root_id: Option<String> = None;

    let mut add_node = |label: String, summary: Option<String>, kind: &str| -> Option<String> {
        if nodes.len() >= MAX_NODES_PER_SEGMENT {
            return None;
        }
        let cleaned = clean_label(&label);
        if cleaned.is_empty() {
            return None;
        }
        let norm = normalize_label_key(&cleaned);
        if let Some(existing) = nodes.iter().find(|n| normalize_label_key(&n.label) == norm) {
            return Some(existing.temp_id.clone());
        }
        let tid = format!("tmp_n{}", nodes.len());
        nodes.push(AiProposalNode {
            temp_id: tid.clone(),
            label: cleaned,
            summary: summary
                .map(|s| {
                    s.trim()
                        .chars()
                        .take(limits::NODE_SUMMARY_MAX)
                        .collect::<String>()
                })
                .filter(|s| !s.is_empty()),
            kind: kind.to_string(),
            props: Map::new(),
            source_ids: Vec::new(),
        });
        Some(tid)
    };

    let mut link_edge = |src: &str, dst: &str, relation: &str, label: Option<String>| {
        if src == dst {
            return;
        }
        if edges
            .iter()
            .any(|e| e.source_ref == src && e.target_ref == dst && e.relation == relation)
        {
            return;
        }
        edges.push(AiProposalEdge {
            temp_id: format!("tmp_e{}", edges.len()),
            source_ref: src.to_string(),
            target_ref: dst.to_string(),
            relation: relation.to_string(),
            label,
            weight: Some(0.8),
            props: Map::new(),
        });
    };

    // Seed an explicit root from title_hint if text does not start with an H1 heading.
    let first_non_empty = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    if !first_non_empty.trim_start().starts_with("# ") {
        if let Some(hint) = title_hint.map(str::trim).filter(|t| !t.is_empty()) {
            if let Some(id) = add_node(hint.to_string(), None, "concept") {
                root_id = Some(id.clone());
                heading_stack.push((1, id));
            }
        }
    }

    type AddNodeFn<'a> = &'a mut dyn FnMut(String, Option<String>, &str) -> Option<String>;
    type LinkEdgeFn<'a> = &'a mut dyn FnMut(&str, &str, &str, Option<String>);

    let mut paragraph_buf: Vec<String> = Vec::new();
    let flush_paragraph = |buf: &mut Vec<String>,
                           heading_stack: &mut Vec<(usize, String)>,
                           root_id: &mut Option<String>,
                           add_node: AddNodeFn<'_>,
                           link_edge: LinkEdgeFn<'_>| {
        if buf.is_empty() {
            return;
        }
        let para = buf.join(" ");
        buf.clear();
        let sentences = split_sentences(&para);
        for sentence in sentences {
            let trimmed = sentence.trim();
            if trimmed.chars().count() < 6 {
                continue;
            }
            // If focus terms are given and we already have several nodes, prioritize relevant sentences.
            if !focus_terms.is_empty() && root_id.is_some() {
                let stoks = significant_tokens(trimmed);
                if stoks.is_disjoint(focus_terms) && trimmed.chars().count() > 140 {
                    continue;
                }
            }
            let (label, summary) = extract_label_and_summary(trimmed);
            let kind = classify_kind(trimmed);
            let relation = detect_relation(trimmed);
            if let Some(nid) = add_node(label, summary, kind) {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, relation, None);
                } else {
                    *root_id = Some(nid.clone());
                    heading_stack.push((1, nid));
                }
            }
        }
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            continue;
        }

        // Skip PDF page markers like "[Page 1]" or treat them as subtle section dividers
        if line.starts_with("[Page ") && line.ends_with(']') {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            continue;
        }

        // 1. Markdown headings (# .. ######)
        if let Some((level, heading_text)) = parse_markdown_heading(line) {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            if let Some(nid) = add_node(heading_text.to_string(), None, "concept") {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, limits::HIERARCHY_RELATION, None);
                } else if root_id.is_none() {
                    root_id = Some(nid.clone());
                } else if let Some(ref root) = root_id {
                    link_edge(root, &nid, limits::HIERARCHY_RELATION, None);
                }
                heading_stack.push((level, nid));
            }
            continue;
        }

        // 2. Bullet or numbered list items
        if let Some(item_text) = parse_list_item(line) {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            let (label, summary) = extract_label_and_summary(item_text);
            let kind = classify_kind(item_text);
            let relation = detect_relation(item_text);
            if let Some(nid) = add_node(label, summary, kind) {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, relation, None);
                } else {
                    root_id = Some(nid.clone());
                    heading_stack.push((1, nid));
                }
            }
            continue;
        }

        // 3. Explicit Term: Definition or Term — Explanation line
        if let Some((term, def)) = parse_term_definition(line) {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            let kind = classify_kind(def);
            let relation = detect_relation(def);
            if let Some(nid) = add_node(term.to_string(), Some(def.to_string()), kind) {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, relation, None);
                } else {
                    root_id = Some(nid.clone());
                    heading_stack.push((1, nid));
                }
            }
            continue;
        }

        // 4. Short standalone title-like line (e.g. PDF section header)
        if paragraph_buf.is_empty() && looks_like_section_header(line) {
            let level = if root_id.is_none() { 1 } else { 2 };
            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            if let Some(nid) = add_node(line.to_string(), None, "concept") {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, limits::HIERARCHY_RELATION, None);
                } else if root_id.is_none() {
                    root_id = Some(nid.clone());
                } else if let Some(ref root) = root_id {
                    link_edge(root, &nid, limits::HIERARCHY_RELATION, None);
                }
                heading_stack.push((level, nid));
                continue;
            }
        }

        paragraph_buf.push(line.to_string());
    }

    flush_paragraph(
        &mut paragraph_buf,
        &mut heading_stack,
        &mut root_id,
        &mut add_node,
        &mut link_edge,
    );

    // 5. Add clean cross-branch `related_to` edges for [[WikiLinks]] and shared key terms
    add_wikilink_edges(text, &nodes, &mut edges);
    add_shared_term_edges(&nodes, &mut edges);

    AiGraphResponse {
        nodes,
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes: Some("Generated instantaneously offline using WeivGraph Local Engine.".to_string()),
    }
}

fn add_wikilink_edges(text: &str, nodes: &[AiProposalNode], edges: &mut Vec<AiProposalEdge>) {
    let by_label: HashMap<String, &str> = nodes
        .iter()
        .map(|n| (normalize_label_key(&n.label), n.temp_id.as_str()))
        .collect();
    let mut rest = text;
    let mut found_ids: Vec<&str> = Vec::new();
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        if let Some(end) = after.find("]]") {
            let target = normalize_label_key(&after[..end]);
            if let Some(&tid) = by_label.get(&target) {
                found_ids.push(tid);
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    for pair in found_ids.windows(2) {
        if pair[0] != pair[1]
            && !edges
                .iter()
                .any(|e| e.source_ref == pair[0] && e.target_ref == pair[1])
        {
            edges.push(AiProposalEdge {
                temp_id: format!("tmp_ew{}", edges.len()),
                source_ref: pair[0].to_string(),
                target_ref: pair[1].to_string(),
                relation: "related_to".to_string(),
                label: Some("references".to_string()),
                weight: Some(0.7),
                props: Map::new(),
            });
        }
    }
}

fn add_shared_term_edges(nodes: &[AiProposalNode], edges: &mut Vec<AiProposalEdge>) {
    if nodes.len() < 3 {
        return;
    }
    let tokens: Vec<HashSet<String>> = nodes
        .iter()
        .map(|n| {
            let mut text = n.label.clone();
            if let Some(s) = &n.summary {
                text.push(' ');
                text.push_str(s);
            }
            significant_tokens(&text)
        })
        .collect();

    let mut added = 0usize;
    for i in 1..nodes.len() {
        for j in (i + 1)..nodes.len() {
            if added >= MAX_LOCAL_CROSS_EDGES {
                return;
            }
            let a = &nodes[i].temp_id;
            let b = &nodes[j].temp_id;
            let already_linked = edges.iter().any(|e| {
                (e.source_ref == *a && e.target_ref == *b)
                    || (e.source_ref == *b && e.target_ref == *a)
            });
            if already_linked {
                continue;
            }
            let overlap: Vec<&String> = tokens[i].intersection(&tokens[j]).collect();
            if overlap.len() >= 2 {
                let shared = overlap
                    .iter()
                    .take(2)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                edges.push(AiProposalEdge {
                    temp_id: format!("tmp_er{}", edges.len()),
                    source_ref: a.clone(),
                    target_ref: b.clone(),
                    relation: "related_to".to_string(),
                    label: Some(shared),
                    weight: Some(0.5),
                    props: Map::new(),
                });
                added += 1;
            }
        }
    }
}

fn parse_markdown_heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        let rest = line[hashes..].trim();
        if !rest.is_empty() && line.as_bytes().get(hashes) == Some(&b' ') {
            return Some((hashes, rest.trim_end_matches('#').trim()));
        }
    }
    None
}

fn parse_list_item(line: &str) -> Option<&str> {
    for prefix in ["- ", "* ", "• ", "▪ ", "+ "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    let digits = line.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && digits <= 3 {
        let after = &line[digits..];
        if let Some(rest) = after
            .strip_prefix(". ")
            .or_else(|| after.strip_prefix(") "))
        {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn parse_term_definition(line: &str) -> Option<(&str, &str)> {
    for sep in [": ", " — ", " – ", " - "] {
        if let Some((left, right)) = line.split_once(sep) {
            let clean_left = left.trim().trim_matches('*').trim_matches('_').trim();
            let clean_right = right.trim();
            let words = clean_left.split_whitespace().count();
            if (1..=7).contains(&words)
                && clean_left.chars().count() <= 64
                && clean_right.chars().count() >= 4
                && !clean_left.contains("http")
            {
                return Some((clean_left, clean_right));
            }
        }
    }
    None
}

fn looks_like_section_header(line: &str) -> bool {
    let words = line.split_whitespace().count();
    if !(1..=8).contains(&words) || line.chars().count() > 64 {
        return false;
    }
    if line.ends_with(['.', '?', '!', ',', ';']) {
        return false;
    }
    let first = line.chars().next().unwrap_or('a');
    first.is_uppercase() || first.is_ascii_digit()
}

fn extract_label_and_summary(raw: &str) -> (String, Option<String>) {
    let cleaned = raw.trim().trim_matches('*').trim();
    if let Some((term, def)) = parse_term_definition(cleaned) {
        return (clean_label(term), Some(def.to_string()));
    }
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    if words.len() <= 7 && cleaned.chars().count() <= 58 {
        return (clean_label(cleaned), None);
    }
    // Derive a concise title phrase from the first clause or first 5-6 meaningful words.
    let first_clause = cleaned
        .split([':', ';', '—', '–', ','])
        .next()
        .unwrap_or(cleaned)
        .trim();
    let label = if first_clause.split_whitespace().count() <= 7
        && first_clause.chars().count() >= 4
        && first_clause.chars().count() <= 58
    {
        clean_label(first_clause)
    } else {
        clean_label(&words.iter().take(6).copied().collect::<Vec<_>>().join(" "))
    };
    (label, Some(cleaned.to_string()))
}

fn clean_label(input: &str) -> String {
    let stripped = input
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .replace("[[", "")
        .replace("]]", "");
    let trimmed = stripped
        .trim()
        .trim_end_matches(['.', ':', ';', ','])
        .trim();
    trimmed.chars().take(limits::NODE_LABEL_MAX).collect()
}

fn classify_kind(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    let has_year = text
        .split(|c: char| !c.is_ascii_digit())
        .any(|tok| tok.len() == 4 && tok.parse::<u32>().is_ok_and(|y| (1700..=2100).contains(&y)));
    if has_year
        || lower.contains("discovered in")
        || lower.contains("launched in")
        || lower.contains("founded in")
        || lower.contains("occurred")
    {
        return "event";
    }
    let has_metric = text.contains('%')
        || lower.contains("million")
        || lower.contains("billion")
        || text.chars().any(|c| c.is_ascii_digit());
    if has_metric {
        return "fact";
    }
    "concept"
}

fn detect_relation(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    if lower.contains("for example")
        || lower.contains("such as")
        || lower.contains("e.g.")
        || lower.contains("example of")
    {
        return "example_of";
    }
    if lower.contains("however")
        || lower.contains("contradicts")
        || lower.contains("unlike ")
        || lower.contains("opposes")
        || lower.contains(" vs ")
        || lower.contains(" versus ")
    {
        return "contradicts";
    }
    if lower.contains("supports")
        || lower.contains("proves")
        || lower.contains("evidence")
        || lower.contains("confirms")
    {
        return "supports";
    }
    if lower.contains("derived from")
        || lower.contains("results in")
        || lower.contains("leads to")
        || lower.contains("causes ")
    {
        return "derived_from";
    }
    limits::HIERARCHY_RELATION
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?') && cur.chars().count() >= 18 {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn split_clauses(text: &str) -> Vec<String> {
    let mut items: Vec<String> = text
        .split(['\n', ';', '.'])
        .map(str::trim)
        .filter(|s| s.chars().count() >= 6)
        .map(ToString::to_string)
        .collect();
    if items.len() <= 1 {
        items = text
            .split(',')
            .map(str::trim)
            .filter(|s| s.chars().count() >= 5)
            .map(ToString::to_string)
            .collect();
    }
    items
}

fn first_sentence(text: &str, max_chars: usize) -> String {
    let first = split_sentences(text)
        .into_iter()
        .next()
        .unwrap_or_else(|| text.to_string());
    first.chars().take(max_chars).collect()
}

fn significant_tokens(text: &str) -> HashSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "onto", "over", "under",
        "about", "above", "below", "between", "through", "during", "before", "after", "while",
        "where", "which", "their", "there", "these", "those", "being", "have", "has", "had",
        "will", "would", "could", "should", "what", "when", "than", "then", "also", "only", "more",
        "most", "some", "such", "very", "each", "other", "your", "they", "them", "been", "were",
        "make", "used", "uses", "using", "based", "concept", "node",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|tok| tok.len() >= 4 && !STOP.contains(&tok.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::parse::parse_model_graph;
    use crate::db::model::ConceptNode;

    #[test]
    fn generates_hierarchical_graph_from_markdown_and_term_definitions() {
        let md = "\
# Photosynthesis

## Light Reactions
- Chlorophyll: Green pigment that absorbs photons in thylakoid membranes.
- ATP Synthesis: Produces energy molecules for the next stage.

## Calvin Cycle
- Carbon Fixation: Converts CO2 into organic sugars using ATP.
- For example, RuBisCO catalyzes the first step of carbon fixation.
";
        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("22222222-2222-4222-8222-222222222222".to_string()),
                title: Some("Biology Notes".to_string()),
                text: md.to_string(),
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        assert!(proposal.nodes.len() >= 5);
        assert!(proposal.nodes.iter().any(|n| n.label == "Photosynthesis"));
        assert!(proposal.nodes.iter().any(|n| n.label == "Chlorophyll"));
        assert!(proposal
            .nodes
            .iter()
            .all(|n| n.source_ids == vec!["22222222-2222-4222-8222-222222222222"]));
        assert!(proposal.edges.iter().any(|e| e.relation == "parent_of"));
        assert!(proposal.edges.iter().any(|e| e.relation == "example_of"));

        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("local proposal passes strict schema validation");
    }

    #[test]
    fn local_assist_finds_shared_term_relations_and_simplifies_duplicates() {
        let project_id = "11111111-1111-4111-8111-111111111111".to_string();
        let n1 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1".to_string();
        let n2 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2".to_string();
        let n3 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa3".to_string();
        let n4 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa4".to_string();
        let mk = |id: &str, label: &str, summary: &str| ConceptNode {
            id: id.to_string(),
            project_id: project_id.clone(),
            label: label.to_string(),
            summary: Some(summary.to_string()),
            kind: "concept".to_string(),
            props: Map::new(),
            source_ids: Vec::new(),
            origin: "user".to_string(),
            created_at: "2026-12-09T00:00:00.000Z".to_string(),
            updated_at: "2026-12-09T00:00:00.000Z".to_string(),
        };
        let graph = KnowledgeGraph {
            project_id: project_id.clone(),
            revision: 1,
            nodes: vec![
                mk(
                    &n1,
                    "Transformer Attention",
                    "Self-attention weights neural sequence tokens",
                ),
                mk(
                    &n2,
                    "Neural Sequence Encoder",
                    "Encodes sequence tokens with self-attention",
                ),
                mk(&n3, "Transformer Attention", "Duplicate entry"),
                mk(&n4, "Tokenizer", "Splits text"),
            ],
            edges: Vec::new(),
            layouts: Vec::new(),
        };

        let found = run_local_assist(AssistAction::FindRelations, &graph, &[], &[]).unwrap();
        let prop = found.proposal.expect("relations proposal");
        assert!(!prop.edges.is_empty());

        let simplified = run_local_assist(AssistAction::Simplify, &graph, &[], &[]).unwrap();
        let simp = simplified.proposal.expect("simplify proposal");
        assert_eq!(simp.removed_node_ids, vec![n3]);

        let explained = run_local_assist(AssistAction::ExplainNode, &graph, &[n1], &[]).unwrap();
        assert!(explained.text.unwrap().contains("Transformer Attention"));
    }
}
