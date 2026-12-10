//! Fast, 100% offline, intelligent Knowledge Graph extraction and local assist engine
//! (`weivgraph-local-v2`). Requires zero API keys, zero network access, and runs in milliseconds.
//!
//! Architecture:
//! - Structured inputs (Markdown headings, nested bullets, slide outlines, `Term: Def` lists):
//!   Indentation-aware tree builder + prose concept extraction for embedded paragraphs.
//! - Unstructured prose (pasted lecture/video notes, PDFs, articles, OCR paragraphs):
//!   Document cleaning → RAKE + Definition Mining concept extraction → 3-level TF-IDF &
//!   co-occurrence topic clustering → 30+ English semantic relation triples with verb labels.

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::Map;

use crate::db::model::KnowledgeGraph;
use crate::error::AppError;
use crate::limits;

use super::assist::{sanitize_assist_proposal, AssistAction};
use super::local_model::{
    extract_concepts_from_code, is_code_line, score_concept_salience, should_keep_concept,
    CandidateContext,
};
use super::local_nlp::{
    are_equivalent_concepts, build_idf, classify_concept_kind, clean_description_prefix,
    clean_document_text, cluster_concepts_into_themes, detect_relation_cue,
    extract_abbreviation_map, extract_prose_concepts, extract_semantic_relations,
    format_concept_label, is_supporting_detail_for_parent, is_valid_concept_phrase,
    mine_sentence_definition, split_sentences_smart, stem_phrase_key, stemmed_token_set,
    stemmed_tokens, synthesize_grounded_description, tfidf_cosine, truncate_sentence,
};
use super::merge::{merge_proposals, normalize_label_key, PartialProposal};
use super::parse::{AiGraphResponse, AiProposalEdge, AiProposalNode};

pub const LOCAL_PROVIDER_ID: &str = "local";
pub const LOCAL_MODEL_ID: &str = "weivgraph-local-ml-v6";

const MAX_NODES_PER_SEGMENT: usize = 30;
const MAX_LOCAL_CROSS_EDGES: usize = 5;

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
    let focus_terms: HashSet<String> = focus.map(stemmed_token_set).unwrap_or_default();

    for segment in segments {
        let cleaned = clean_document_text(&segment.text);
        let trimmed = cleaned.trim();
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
        AssistAction::ExplainNode => explain_node_local(graph, node_ids),
        AssistAction::SummarizeNode => summarize_node_local(graph, node_ids),
        AssistAction::ExplainRelation => explain_relation_local(graph, node_ids, edge_ids),
        AssistAction::FindRelations => find_relations_local(graph),
        AssistAction::Simplify => simplify_local(graph),
        AssistAction::Improve => improve_local(graph),
        AssistAction::ExpandNode => expand_node_local(graph, node_ids),
    }
}

fn explain_node_local(
    graph: &KnowledgeGraph,
    node_ids: &[String],
) -> Result<LocalAssistOutput, AppError> {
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
    let related: Vec<String> = graph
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
            let other = graph.nodes.iter().find(|n| n.id == *other_id)?;
            let rel = e.label.as_deref().unwrap_or(e.relation.as_str());
            Some(format!("{} ({rel})", other.label))
        })
        .collect();

    let degree = parents.len() + children.len() + related.len();
    let role = if degree == 0 {
        "standalone node"
    } else if parents.is_empty() && !children.is_empty() {
        "root / theme hub"
    } else if children.len() >= 3 || degree >= 4 {
        "central hub"
    } else if !related.is_empty() && !parents.is_empty() {
        "bridge concept"
    } else {
        "leaf concept"
    };

    let mut lines = vec![format!("{} — {} ({role})", node.label, node.kind)];
    if let Some(summary) = node
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(summary.to_string());
    }
    if !parents.is_empty() {
        lines.push(format!("Belongs under: {}.", parents.join(", ")));
    }
    if !children.is_empty() {
        lines.push(format!("Breaks down into: {}.", children.join(", ")));
    }
    if !related.is_empty() {
        lines.push(format!("Semantic links: {}.", related.join(", ")));
    }
    if degree == 0 {
        lines.push(
            "Currently unconnected. Run 'Improve Structure' or 'Find Missing Connections' to place it automatically."
                .to_string(),
        );
    }
    Ok(LocalAssistOutput {
        text: Some(lines.join("\n\n")),
        proposal: None,
        warnings: Vec::new(),
    })
}

fn summarize_node_local(
    graph: &KnowledgeGraph,
    node_ids: &[String],
) -> Result<LocalAssistOutput, AppError> {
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
        .map(|s| {
            split_sentences_smart(s)
                .into_iter()
                .next()
                .unwrap_or_else(|| s.to_string())
        })
        .unwrap_or_else(|| format!("Key {} in this knowledge graph.", node.kind));
    let text = if children.is_empty() {
        base
    } else {
        format!("{base} Covers: {}.", children.join(", "))
    };
    Ok(LocalAssistOutput {
        text: Some(truncate_sentence(&text, limits::NODE_SUMMARY_MAX)),
        proposal: None,
        warnings: Vec::new(),
    })
}

fn explain_relation_local(
    graph: &KnowledgeGraph,
    node_ids: &[String],
    edge_ids: &[String],
) -> Result<LocalAssistOutput, AppError> {
    let (src_id, dst_id, direct_rel) = if let Some(edge_id) = edge_ids.first() {
        let edge = graph
            .edges
            .iter()
            .find(|e| e.id == *edge_id)
            .ok_or_else(|| AppError::not_found("Selected link was not found"))?;
        let rel = edge
            .label
            .as_deref()
            .unwrap_or(edge.relation.as_str())
            .to_string();
        (
            edge.source_node_id.clone(),
            edge.target_node_id.clone(),
            Some(rel),
        )
    } else if node_ids.len() >= 2 {
        let direct = graph
            .edges
            .iter()
            .find(|e| {
                (e.source_node_id == node_ids[0] && e.target_node_id == node_ids[1])
                    || (e.source_node_id == node_ids[1] && e.target_node_id == node_ids[0])
            })
            .map(|e| {
                e.label
                    .as_deref()
                    .unwrap_or(e.relation.as_str())
                    .to_string()
            });
        (node_ids[0].clone(), node_ids[1].clone(), direct)
    } else {
        return Err(AppError::validation(
            "Select a link or two nodes to explain their connection",
        ));
    };

    let src = graph
        .nodes
        .iter()
        .find(|n| n.id == src_id)
        .ok_or_else(|| AppError::not_found("Source node not found"))?;
    let dst = graph
        .nodes
        .iter()
        .find(|n| n.id == dst_id)
        .ok_or_else(|| AppError::not_found("Target node not found"))?;

    let mut lines = Vec::new();
    if let Some(rel) = direct_rel {
        lines.push(format!(
            "Direct link: \"{}\" —[{rel}]→ \"{}\".",
            src.label, dst.label
        ));
    } else if let Some(path) = shortest_path_labels(graph, &src.id, &dst.id) {
        lines.push(format!(
            "Indirect path ({} hops): {}.",
            path.len().saturating_sub(1),
            path.join(" → ")
        ));
    } else {
        lines.push(format!(
            "\"{}\" and \"{}\" are not yet connected by any path.",
            src.label, dst.label
        ));
    }

    let tok_a = stemmed_token_set(&format!(
        "{} {}",
        src.label,
        src.summary.as_deref().unwrap_or("")
    ));
    let tok_b = stemmed_token_set(&format!(
        "{} {}",
        dst.label,
        dst.summary.as_deref().unwrap_or("")
    ));
    let shared: Vec<&str> = tok_a
        .intersection(&tok_b)
        .map(String::as_str)
        .take(5)
        .collect();
    if !shared.is_empty() {
        lines.push(format!("Shared concepts/terms: {}.", shared.join(", ")));
    }

    Ok(LocalAssistOutput {
        text: Some(lines.join("\n\n")),
        proposal: None,
        warnings: Vec::new(),
    })
}

fn shortest_path_labels(graph: &KnowledgeGraph, start: &str, goal: &str) -> Option<Vec<String>> {
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in &graph.edges {
        adj.entry(e.source_node_id.as_str())
            .or_default()
            .push(e.target_node_id.as_str());
        adj.entry(e.target_node_id.as_str())
            .or_default()
            .push(e.source_node_id.as_str());
    }
    let mut visited: HashSet<&str> = HashSet::new();
    let mut parent: HashMap<&str, &str> = HashMap::new();
    let mut q: VecDeque<&str> = VecDeque::new();
    visited.insert(start);
    q.push_back(start);

    while let Some(cur) = q.pop_front() {
        if cur == goal {
            let mut ids = vec![goal];
            let mut step = goal;
            while let Some(&prev) = parent.get(step) {
                ids.push(prev);
                step = prev;
            }
            ids.reverse();
            let labels = ids
                .into_iter()
                .filter_map(|id| graph.nodes.iter().find(|n| n.id == id))
                .map(|n| n.label.clone())
                .collect();
            return Some(labels);
        }
        if let Some(neighbors) = adj.get(cur) {
            for &next in neighbors {
                if visited.insert(next) {
                    parent.insert(next, cur);
                    q.push_back(next);
                }
            }
        }
    }
    None
}

fn find_relations_local(graph: &KnowledgeGraph) -> Result<LocalAssistOutput, AppError> {
    if graph.nodes.len() < 2 {
        return Err(AppError::validation(
            "Add at least 2 nodes to find missing connections",
        ));
    }

    let docs: Vec<Vec<String>> = graph
        .nodes
        .iter()
        .map(|n| {
            let mut combined = n.label.clone();
            if let Some(s) = &n.summary {
                combined.push(' ');
                combined.push_str(s);
            }
            stemmed_tokens(&combined)
        })
        .collect();
    let idf = build_idf(&docs);

    let mut scored: Vec<(f64, usize, usize, &'static str, String)> = Vec::new();
    for i in 0..graph.nodes.len() {
        for j in (i + 1)..graph.nodes.len() {
            let (sim, top_terms) = tfidf_cosine(&docs[i], &docs[j], &idf);
            let a_lower = graph.nodes[i].label.to_ascii_lowercase();
            let b_lower = graph.nodes[j].label.to_ascii_lowercase();
            let sum_a = graph.nodes[i].summary.as_deref().unwrap_or("");
            let sum_b = graph.nodes[j].summary.as_deref().unwrap_or("");

            // Check if one node's summary explicitly mentions the other node's label!
            let a_mentions_b = b_lower.len() >= 3 && sum_a.to_ascii_lowercase().contains(&b_lower);
            let b_mentions_a = a_lower.len() >= 3 && sum_b.to_ascii_lowercase().contains(&a_lower);

            if a_mentions_b || b_mentions_a {
                let (src, dst, ctx) = if a_mentions_b {
                    (i, j, sum_a)
                } else {
                    (j, i, sum_b)
                };
                let (rel, lbl) = detect_relation_cue(ctx).unwrap_or(("related_to", "references"));
                scored.push((sim + 1.0, src, dst, rel, lbl.to_string()));
            } else if sim >= 0.22 && !top_terms.is_empty() {
                let (rel, lbl) = detect_relation_cue(&format!("{sum_a} {sum_b}"))
                    .map(|(r, l)| (r, l.to_string()))
                    .unwrap_or(("related_to", top_terms.join(", ")));
                scored.push((sim, i, j, rel, lbl));
            }
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let edges: Vec<AiProposalEdge> = scored
        .into_iter()
        .take(12)
        .enumerate()
        .map(|(idx, (score, i, j, rel, label))| AiProposalEdge {
            temp_id: format!("tmp_le_{idx}"),
            source_ref: graph.nodes[i].id.clone(),
            target_ref: graph.nodes[j].id.clone(),
            relation: rel.to_string(),
            label: Some(label),
            weight: Some((score.min(1.0) * 0.85).max(0.45)),
            props: Map::new(),
        })
        .collect();

    let raw = AiGraphResponse {
        nodes: Vec::new(),
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes: Some(
            "Discovered connections via TF-IDF similarity and cross-summary concept mentions."
                .to_string(),
        ),
    };
    let (clean, warnings) = sanitize_assist_proposal(AssistAction::FindRelations, graph, raw);
    if clean.edges.is_empty() {
        return Err(AppError::validation(
            "No new missing connections found locally. Try Cloud AI for deeper conceptual links.",
        ));
    }
    Ok(LocalAssistOutput {
        text: None,
        proposal: Some(clean),
        warnings,
    })
}

fn simplify_local(graph: &KnowledgeGraph) -> Result<LocalAssistOutput, AppError> {
    if graph.nodes.len() < 2 {
        return Err(AppError::validation("Graph has too few nodes to simplify"));
    }

    // Score each node by richness (degree + summary length) so we always keep the better copy.
    let mut degree: HashMap<&str, usize> = HashMap::new();
    for e in &graph.edges {
        *degree.entry(e.source_node_id.as_str()).or_insert(0) += 1;
        *degree.entry(e.target_node_id.as_str()).or_insert(0) += 1;
    }

    let mut ordered: Vec<usize> = (0..graph.nodes.len()).collect();
    ordered.sort_by(|&a, &b| {
        let ra = degree.get(graph.nodes[a].id.as_str()).copied().unwrap_or(0) * 100
            + graph.nodes[a].summary.as_deref().map_or(0, str::len);
        let rb = degree.get(graph.nodes[b].id.as_str()).copied().unwrap_or(0) * 100
            + graph.nodes[b].summary.as_deref().map_or(0, str::len);
        rb.cmp(&ra)
    });

    let mut seen_exact: HashSet<String> = HashSet::new();
    let mut seen_stem: HashSet<String> = HashSet::new();
    let mut removed_node_ids: Vec<String> = Vec::new();

    for idx in ordered {
        let node = &graph.nodes[idx];
        let exact = normalize_label_key(&node.label);
        let stem = stem_phrase_key(&node.label);
        let dup_exact = !seen_exact.insert(exact);
        let dup_stem = !stem.is_empty() && !seen_stem.insert(stem);
        if dup_exact || dup_stem {
            removed_node_ids.push(node.id.clone());
        }
    }

    if removed_node_ids.is_empty() {
        return Err(AppError::validation(
            "No duplicate or near-duplicate concepts found locally. Graph is already clean.",
        ));
    }

    let raw = AiGraphResponse {
        nodes: Vec::new(),
        edges: Vec::new(),
        removed_node_ids,
        removed_edge_ids: Vec::new(),
        notes: Some(
            "Removed exact and plural/stem near-duplicate concepts while preserving the richer node."
                .to_string(),
        ),
    };
    let (clean, warnings) = sanitize_assist_proposal(AssistAction::Simplify, graph, raw);
    Ok(LocalAssistOutput {
        text: None,
        proposal: Some(clean),
        warnings,
    })
}

fn improve_local(graph: &KnowledgeGraph) -> Result<LocalAssistOutput, AppError> {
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

    let connected: Vec<usize> = (0..graph.nodes.len())
        .filter(|&i| degree.get(graph.nodes[i].id.as_str()).copied().unwrap_or(0) > 0)
        .collect();
    let fallback_hub = (0..graph.nodes.len())
        .max_by_key(|&i| degree.get(graph.nodes[i].id.as_str()).copied().unwrap_or(0))
        .expect("checked len >= 2");

    let orphans: Vec<usize> = (0..graph.nodes.len())
        .filter(|&i| {
            i != fallback_hub && degree.get(graph.nodes[i].id.as_str()).copied().unwrap_or(0) == 0
        })
        .collect();

    if orphans.is_empty() {
        return Err(AppError::validation(
            "All nodes are already connected. Try 'Find Missing Connections' to add cross-links.",
        ));
    }

    let docs: Vec<Vec<String>> = graph
        .nodes
        .iter()
        .map(|n| {
            stemmed_tokens(&format!(
                "{} {}",
                n.label,
                n.summary.as_deref().unwrap_or("")
            ))
        })
        .collect();
    let idf = build_idf(&docs);

    let candidate_parents = if connected.is_empty() {
        vec![fallback_hub]
    } else {
        connected
    };

    let edges: Vec<AiProposalEdge> = orphans
        .into_iter()
        .enumerate()
        .map(|(idx, orphan_idx)| {
            let best_parent = candidate_parents
                .iter()
                .copied()
                .max_by(|&a, &b| {
                    let (sa, _) = tfidf_cosine(&docs[orphan_idx], &docs[a], &idf);
                    let (sb, _) = tfidf_cosine(&docs[orphan_idx], &docs[b], &idf);
                    sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap_or(fallback_hub);
            AiProposalEdge {
                temp_id: format!("tmp_imp_{idx}"),
                source_ref: graph.nodes[best_parent].id.clone(),
                target_ref: graph.nodes[orphan_idx].id.clone(),
                relation: limits::HIERARCHY_RELATION.to_string(),
                label: None,
                weight: Some(0.65),
                props: Map::new(),
            }
        })
        .collect();

    let raw = AiGraphResponse {
        nodes: Vec::new(),
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes: Some(
            "Connected standalone concepts to their most semantically similar parent nodes."
                .to_string(),
        ),
    };
    let (clean, warnings) = sanitize_assist_proposal(AssistAction::Improve, graph, raw);
    Ok(LocalAssistOutput {
        text: None,
        proposal: Some(clean),
        warnings,
    })
}

fn expand_node_local(
    graph: &KnowledgeGraph,
    node_ids: &[String],
) -> Result<LocalAssistOutput, AppError> {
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
            "Add a description to this node to extract sub-concepts locally, or switch to Cloud AI for creative expansion.",
        ));
    }

    let parent_stem = stem_phrase_key(&node.label);
    let sentences = split_sentences_smart(summary);
    let extracted = extract_prose_concepts(&sentences, Some(&node.label), &HashSet::new(), 6);

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut stem_to_tid: HashMap<String, String> = HashMap::new();

    for concept in extracted {
        if concept.stem_key == parent_stem
            || normalize_label_key(&concept.label) == normalize_label_key(&node.label)
        {
            continue;
        }
        let tid = format!("tmp_exp_{}", nodes.len());
        stem_to_tid.insert(concept.stem_key.clone(), tid.clone());
        let (rel, rel_lbl) = concept
            .summary
            .as_deref()
            .and_then(detect_relation_cue)
            .map(|(r, l)| (r, Some(l.to_string())))
            .unwrap_or((limits::HIERARCHY_RELATION, None));
        nodes.push(AiProposalNode {
            temp_id: tid.clone(),
            label: concept.label,
            summary: concept.summary,
            kind: concept.kind.to_string(),
            props: Map::new(),
            source_ids: node.source_ids.clone(),
        });
        edges.push(AiProposalEdge {
            temp_id: format!("tmp_expe_{}", edges.len()),
            source_ref: node.id.clone(),
            target_ref: tid,
            relation: rel.to_string(),
            label: rel_lbl,
            weight: Some(0.8),
            props: Map::new(),
        });
    }

    // Fallback for very short comma-separated summaries where RAKE yields nothing new.
    if nodes.is_empty() {
        for clause in split_clauses(summary).into_iter().take(5) {
            let label = format_concept_label(&clause);
            if label.is_empty() || normalize_label_key(&label) == normalize_label_key(&node.label) {
                continue;
            }
            let tid = format!("tmp_exp_{}", nodes.len());
            nodes.push(AiProposalNode {
                temp_id: tid.clone(),
                label,
                summary: None,
                kind: classify_concept_kind(&clause).to_string(),
                props: Map::new(),
                source_ids: node.source_ids.clone(),
            });
            edges.push(AiProposalEdge {
                temp_id: format!("tmp_expe_{}", edges.len()),
                source_ref: node.id.clone(),
                target_ref: tid,
                relation: limits::HIERARCHY_RELATION.to_string(),
                label: None,
                weight: Some(0.75),
                props: Map::new(),
            });
        }
    }

    if nodes.is_empty() {
        return Err(AppError::validation(
            "Could not extract new sub-concepts locally. Switch to Cloud AI for creative expansion.",
        ));
    }

    let raw = AiGraphResponse {
        nodes,
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes: Some(format!(
            "Extracted {} sub-concepts from \"{}\".",
            stem_to_tid.len().max(1),
            node.label
        )),
    };
    let (clean, warnings) = sanitize_assist_proposal(AssistAction::ExpandNode, graph, raw);
    Ok(LocalAssistOutput {
        text: None,
        proposal: Some(clean),
        warnings,
    })
}

/// Detect whether an input segment is primarily structured (Markdown headings, nested lists,
/// `Term: Definition` lines) or unstructured prose (paragraphs, transcripts, articles).
fn is_structured_input(text: &str) -> bool {
    let mut non_empty = 0usize;
    let mut structured = 0usize;
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        non_empty += 1;
        if parse_markdown_heading(trimmed).is_some()
            || parse_indented_list_item(raw_line).is_some()
            || parse_term_definition(trimmed).is_some()
        {
            structured += 1;
        }
    }
    if non_empty == 0 {
        return false;
    }
    structured >= 2 && (structured * 100 / non_empty) >= 35
}

/// Separate programming code lines (and fenced ``` blocks) from natural-language
/// headings, bullets, and prose so code syntax is distilled semantically instead of
/// becoming noisy syntax nodes.
fn partition_code_and_text(text: &str) -> (String, Vec<String>) {
    let mut prose_lines: Vec<&str> = Vec::new();
    let mut code_lines: Vec<String> = Vec::new();
    let mut in_fence = false;

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            if !trimmed.is_empty() {
                code_lines.push(trimmed.to_string());
            }
            continue;
        }
        if !trimmed.is_empty() && is_code_line(trimmed) {
            code_lines.push(trimmed.to_string());
        } else {
            prose_lines.push(raw_line);
        }
    }

    (prose_lines.join("\n"), code_lines)
}

fn build_segment_graph(
    text: &str,
    title_hint: Option<&str>,
    focus_terms: &HashSet<String>,
) -> AiGraphResponse {
    let (clean_text, code_lines) = partition_code_and_text(text);
    let trimmed_text = clean_text.trim();

    let mut response = if trimmed_text.is_empty() {
        AiGraphResponse {
            nodes: Vec::new(),
            edges: Vec::new(),
            removed_node_ids: Vec::new(),
            removed_edge_ids: Vec::new(),
            notes: None,
        }
    } else if is_structured_input(trimmed_text) {
        build_structured_graph(trimmed_text, title_hint, focus_terms)
    } else {
        build_prose_graph(trimmed_text, title_hint, focus_terms)
    };

    // Distill any embedded code blocks into clean high-level concepts (e.g. Node Structure,
    // Dynamic Memory Allocation, List Traversal) and attach under the root concept.
    let code_concepts = extract_concepts_from_code(&code_lines);
    if !code_concepts.is_empty() {
        if response.nodes.is_empty() {
            let root_label = title_hint
                .map(format_concept_label)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Code Architecture".to_string());
            response.nodes.push(AiProposalNode {
                temp_id: "tmp_n0".to_string(),
                label: root_label,
                summary: Some("Core concepts distilled from code.".to_string()),
                kind: "concept".to_string(),
                props: Map::new(),
                source_ids: Vec::new(),
            });
        }
        let root_tid = response.nodes[0].temp_id.clone();
        for cc in code_concepts {
            let norm = normalize_label_key(&cc.label);
            if response
                .nodes
                .iter()
                .any(|n| normalize_label_key(&n.label) == norm)
            {
                continue;
            }
            let tid = format!("tmp_nc{}", response.nodes.len());
            response.nodes.push(AiProposalNode {
                temp_id: tid.clone(),
                label: cc.label,
                summary: Some(cc.summary),
                kind: cc.kind.to_string(),
                props: Map::new(),
                source_ids: Vec::new(),
            });
            response.edges.push(AiProposalEdge {
                temp_id: format!("tmp_ec{}", response.edges.len()),
                source_ref: root_tid.clone(),
                target_ref: tid,
                relation: limits::HIERARCHY_RELATION.to_string(),
                label: None,
                weight: Some(0.8),
                props: Map::new(),
            });
        }
        response.notes = Some(format!(
            "Extracted {} high-signal concepts and {} links offline (Local ML Engine v3).",
            response.nodes.len(),
            response.edges.len()
        ));
    }

    // Final Quality-Control Pass:
    // 1) Consolidate duplicate / abbreviation-full-form nodes
    // 2) Synthesize grounded descriptions for headings/nodes lacking one
    // 3) Clean redundant title prefixes on descriptions
    // 4) Fold weak redundant leaf nodes into their parent description
    // 5) Prune empty structural containers & dangling edges
    if !response.nodes.is_empty() {
        quality_control_pass(&mut response, trimmed_text);
        response.notes = Some(format!(
            "Extracted {} high-signal concepts and {} verified relationships offline (Local ML Engine v6).",
            response.nodes.len(),
            response.edges.len()
        ));
    }

    response
}

fn append_to_summary(existing: &mut Option<String>, addition: &str) {
    let add = addition.trim();
    if add.is_empty() {
        return;
    }
    match existing {
        Some(cur) if !cur.trim().is_empty() => {
            if cur.to_ascii_lowercase().contains(&add.to_ascii_lowercase()) {
                return;
            }
            let combined = format!("{} {add}", cur.trim());
            *cur = truncate_sentence(&combined, limits::NODE_SUMMARY_MAX);
        }
        _ => {
            *existing = Some(truncate_sentence(add, limits::NODE_SUMMARY_MAX));
        }
    }
}

/// Final Quality-Control Pass mirroring researcher review before returning the graph.
fn quality_control_pass(response: &mut AiGraphResponse, source_text: &str) {
    let abbr_map = extract_abbreviation_map(source_text);
    let sentences = split_sentences_smart(source_text);

    // 1. Consolidate equivalent concepts (abbreviations <-> full forms, synonyms, near-duplicates).
    let mut alias_to_canonical: HashMap<String, String> = HashMap::new();
    let mut kept_nodes: Vec<AiProposalNode> = Vec::new();
    for node in response.nodes.drain(..) {
        if let Some(target) = kept_nodes
            .iter_mut()
            .find(|prev| are_equivalent_concepts(&prev.label, &node.label, &abbr_map))
        {
            // Keep the fuller / more descriptive label when merging acronym into full name.
            if node.label.len() > target.label.len()
                && node.label.split_whitespace().count() <= 5
                && !target.label.contains('(')
            {
                target.label = node.label;
            }
            if let Some(ref sum) = node.summary {
                append_to_summary(&mut target.summary, sum);
            }
            for sid in node.source_ids {
                if !target.source_ids.contains(&sid) {
                    target.source_ids.push(sid);
                }
            }
            alias_to_canonical.insert(node.temp_id, target.temp_id.clone());
        } else {
            alias_to_canonical.insert(node.temp_id.clone(), node.temp_id.clone());
            kept_nodes.push(node);
        }
    }
    response.nodes = kept_nodes;

    // Rewire edges after consolidation, removing self-loops and duplicate edges.
    let mut dedup_edges: Vec<AiProposalEdge> = Vec::new();
    for mut edge in response.edges.drain(..) {
        if let Some(mapped) = alias_to_canonical.get(&edge.source_ref) {
            edge.source_ref = mapped.clone();
        }
        if let Some(mapped) = alias_to_canonical.get(&edge.target_ref) {
            edge.target_ref = mapped.clone();
        }
        if edge.source_ref == edge.target_ref {
            continue;
        }
        if !dedup_edges.iter().any(|e| {
            e.source_ref == edge.source_ref
                && e.target_ref == edge.target_ref
                && e.relation == edge.relation
        }) {
            dedup_edges.push(edge);
        }
    }
    response.edges = dedup_edges;

    // 2. Clean redundant title prefixes & synthesize grounded descriptions for nodes lacking one.
    let parent_of: HashMap<String, String> = response
        .edges
        .iter()
        .filter(|e| e.relation == limits::HIERARCHY_RELATION)
        .map(|e| (e.target_ref.clone(), e.source_ref.clone()))
        .collect();
    let summaries_snapshot: HashMap<String, String> = response
        .nodes
        .iter()
        .filter_map(|n| n.summary.as_ref().map(|s| (n.temp_id.clone(), s.clone())))
        .collect();

    for node in &mut response.nodes {
        if let Some(ref mut s) = node.summary {
            *s = clean_description_prefix(&node.label, s);
        } else if !sentences.is_empty() {
            let parent_sum = parent_of
                .get(&node.temp_id)
                .and_then(|pid| summaries_snapshot.get(pid))
                .map(String::as_str);
            node.summary = synthesize_grounded_description(&node.label, parent_sum, &sentences);
        }
    }

    // 3. Fold weak redundant leaf nodes into their parent's summary if graph has > 4 nodes.
    if response.nodes.len() > 4 {
        let mut child_count: HashMap<String, usize> = HashMap::new();
        let mut semantic_deg: HashMap<String, usize> = HashMap::new();
        for e in &response.edges {
            if e.relation == limits::HIERARCHY_RELATION {
                *child_count.entry(e.source_ref.clone()).or_insert(0) += 1;
            } else {
                *semantic_deg.entry(e.source_ref.clone()).or_insert(0) += 1;
                *semantic_deg.entry(e.target_ref.clone()).or_insert(0) += 1;
            }
        }

        let mut to_fold: HashMap<String, (String, String)> = HashMap::new();
        for (idx, node) in response.nodes.iter().enumerate() {
            if idx == 0 {
                continue; // Never fold root
            }
            let children = child_count.get(&node.temp_id).copied().unwrap_or(0);
            let sem_links = semantic_deg.get(&node.temp_id).copied().unwrap_or(0);
            if children > 0 || sem_links > 0 {
                continue;
            }
            if let Some(parent_id) = parent_of.get(&node.temp_id) {
                let ctx = CandidateContext {
                    has_definition: node.summary.as_deref().is_some_and(|s| s.len() >= 20),
                    is_heading: false,
                    rake_norm: 0.40,
                    tfidf_norm: 0.40,
                    mention_spread: 0.25,
                    in_relation: false,
                    focus_match: false,
                };
                let prob = score_concept_salience(&node.label, ctx);
                if prob < 0.54 {
                    let text_to_fold = node.summary.clone().unwrap_or_else(|| node.label.clone());
                    to_fold.insert(node.temp_id.clone(), (parent_id.clone(), text_to_fold));
                }
            }
        }

        if !to_fold.is_empty() {
            for (parent_id, text_to_fold) in to_fold.values() {
                if let Some(parent) = response.nodes.iter_mut().find(|n| n.temp_id == *parent_id) {
                    append_to_summary(&mut parent.summary, text_to_fold);
                }
            }
            response.nodes.retain(|n| !to_fold.contains_key(&n.temp_id));
            response.edges.retain(|e| {
                !to_fold.contains_key(&e.source_ref) && !to_fold.contains_key(&e.target_ref)
            });
        }
    }

    // 4. Prune any dangling edges whose endpoints were removed.
    let valid_ids: HashSet<String> = response.nodes.iter().map(|n| n.temp_id.clone()).collect();
    response
        .edges
        .retain(|e| valid_ids.contains(&e.source_ref) && valid_ids.contains(&e.target_ref));
}

/// Intelligent Prose Pipeline:
/// Cleans text → extracts high-signal concepts (RAKE + Definitions + Proper Nouns) →
/// elects a central root → clusters concepts into 3-5 balanced theme hubs →
/// extracts typed semantic relation triples with verb labels → adds TF-IDF cross-links.
fn build_prose_graph(
    text: &str,
    title_hint: Option<&str>,
    focus_terms: &HashSet<String>,
) -> AiGraphResponse {
    let sentences = split_sentences_smart(text);
    let word_count = text.split_whitespace().count();
    let target_concepts = match word_count {
        0..=60 => 7,
        61..=160 => 11,
        161..=350 => 15,
        _ => 20,
    };

    let concepts = extract_prose_concepts(&sentences, title_hint, focus_terms, target_concepts);
    if concepts.is_empty() {
        // Ultra-short fallback: create a single clean concept node.
        let label = title_hint
            .map(format_concept_label)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format_concept_label(text));
        if label.is_empty() {
            return AiGraphResponse {
                nodes: Vec::new(),
                edges: Vec::new(),
                removed_node_ids: Vec::new(),
                removed_edge_ids: Vec::new(),
                notes: None,
            };
        }
        return AiGraphResponse {
            nodes: vec![AiProposalNode {
                temp_id: "tmp_n0".to_string(),
                label,
                summary: Some(truncate_sentence(text, limits::NODE_SUMMARY_MAX)),
                kind: classify_concept_kind(text).to_string(),
                props: Map::new(),
                source_ids: Vec::new(),
            }],
            edges: Vec::new(),
            removed_node_ids: Vec::new(),
            removed_edge_ids: Vec::new(),
            notes: Some("Extracted locally with WeivGraph Local Engine v2.".to_string()),
        };
    }

    let mut nodes: Vec<AiProposalNode> = Vec::new();
    let mut edges: Vec<AiProposalEdge> = Vec::new();
    let mut stem_to_tid: HashMap<String, String> = HashMap::new();

    // 1. Determine root concept (prefer a clean title_hint; otherwise promote top concept).
    let root_tid: String;
    let root_stem: String;
    let clean_title = title_hint
        .map(format_concept_label)
        .filter(|t| !t.is_empty() && is_valid_concept_phrase(t));

    if let Some(title) = clean_title {
        let t_stem = stem_phrase_key(&title);
        if let Some(existing_idx) = concepts.iter().position(|c| c.stem_key == t_stem) {
            let c = &concepts[existing_idx];
            root_tid = "tmp_n0".to_string();
            root_stem = c.stem_key.clone();
            nodes.push(AiProposalNode {
                temp_id: root_tid.clone(),
                label: c.label.clone(),
                summary: c.summary.clone(),
                kind: c.kind.to_string(),
                props: Map::new(),
                source_ids: Vec::new(),
            });
            stem_to_tid.insert(root_stem.clone(), root_tid.clone());
        } else {
            root_tid = "tmp_n0".to_string();
            root_stem = t_stem;
            let lead_summary = sentences
                .first()
                .map(|s| truncate_sentence(s, limits::NODE_SUMMARY_MAX));
            nodes.push(AiProposalNode {
                temp_id: root_tid.clone(),
                label: title,
                summary: lead_summary,
                kind: "concept".to_string(),
                props: Map::new(),
                source_ids: Vec::new(),
            });
            stem_to_tid.insert(root_stem.clone(), root_tid.clone());
        }
    } else {
        let top = &concepts[0];
        root_tid = "tmp_n0".to_string();
        root_stem = top.stem_key.clone();
        nodes.push(AiProposalNode {
            temp_id: root_tid.clone(),
            label: top.label.clone(),
            summary: top.summary.clone(),
            kind: top.kind.to_string(),
            props: Map::new(),
            source_ids: Vec::new(),
        });
        stem_to_tid.insert(root_stem.clone(), root_tid.clone());
    }

    // 2. Add remaining extracted concepts.
    let mut concept_tids: Vec<String> = Vec::with_capacity(concepts.len());
    for c in &concepts {
        if let Some(existing) = stem_to_tid.get(&c.stem_key) {
            concept_tids.push(existing.clone());
            continue;
        }
        let tid = format!("tmp_n{}", nodes.len());
        nodes.push(AiProposalNode {
            temp_id: tid.clone(),
            label: c.label.clone(),
            summary: c.summary.clone(),
            kind: c.kind.to_string(),
            props: Map::new(),
            source_ids: Vec::new(),
        });
        stem_to_tid.insert(c.stem_key.clone(), tid.clone());
        concept_tids.push(tid);
    }

    // 3. Build balanced 3-level hierarchy: Root -> Theme Hubs -> Child Concepts.
    let (hubs, parent_map) = cluster_concepts_into_themes(&concepts, Some(&root_stem));
    let mut has_parent: HashSet<String> = HashSet::new();
    has_parent.insert(root_tid.clone());

    for &hub_idx in &hubs {
        let hub_tid = &concept_tids[hub_idx];
        if hub_tid != &root_tid && has_parent.insert(hub_tid.clone()) {
            edges.push(AiProposalEdge {
                temp_id: format!("tmp_e{}", edges.len()),
                source_ref: root_tid.clone(),
                target_ref: hub_tid.clone(),
                relation: limits::HIERARCHY_RELATION.to_string(),
                label: None,
                weight: Some(0.85),
                props: Map::new(),
            });
        }
    }

    for (child_idx, hub_idx) in parent_map {
        let child_tid = &concept_tids[child_idx];
        let hub_tid = &concept_tids[hub_idx];
        if child_tid != hub_tid && has_parent.insert(child_tid.clone()) {
            edges.push(AiProposalEdge {
                temp_id: format!("tmp_e{}", edges.len()),
                source_ref: hub_tid.clone(),
                target_ref: child_tid.clone(),
                relation: limits::HIERARCHY_RELATION.to_string(),
                label: None,
                weight: Some(0.75),
                props: Map::new(),
            });
        }
    }

    // 4. Add typed semantic relation triples extracted from prose sentences!
    let triples = extract_semantic_relations(&sentences, &concepts);
    for triple in triples {
        let (Some(src), Some(dst)) = (
            stem_to_tid.get(&triple.source_key),
            stem_to_tid.get(&triple.target_key),
        ) else {
            continue;
        };
        if src == dst {
            continue;
        }
        // Keep hierarchy single-parent & acyclic: demote extra `parent_of` triples to `related_to`.
        let rel = if triple.relation == limits::HIERARCHY_RELATION && has_parent.contains(dst) {
            "related_to"
        } else {
            if triple.relation == limits::HIERARCHY_RELATION {
                has_parent.insert(dst.clone());
            }
            triple.relation
        };
        if !edges
            .iter()
            .any(|e| e.source_ref == *src && e.target_ref == *dst && e.relation == rel)
        {
            edges.push(AiProposalEdge {
                temp_id: format!("tmp_et{}", edges.len()),
                source_ref: src.clone(),
                target_ref: dst.clone(),
                relation: rel.to_string(),
                label: Some(triple.label.to_string()),
                weight: Some(triple.weight),
                props: Map::new(),
            });
        }
    }

    // 5. Add [[WikiLinks]] and subtle TF-IDF cross-branch semantic links.
    add_wikilink_edges(text, &nodes, &mut edges);
    add_tfidf_cross_edges(&nodes, &mut edges, 6);

    let notes = Some(format!(
        "Extracted {} key concepts and {} relationships offline (Local Engine v2).",
        nodes.len(),
        edges.len()
    ));
    AiGraphResponse {
        nodes,
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes,
    }
}

/// Indentation-aware Structured Parser for Markdown headings, nested bullet trees,
/// slide outlines, and `Term: Definition` notes — with prose concept extraction for
/// any long narrative paragraphs embedded inside sections.
fn build_structured_graph(
    text: &str,
    title_hint: Option<&str>,
    focus_terms: &HashSet<String>,
) -> AiGraphResponse {
    let mut nodes: Vec<AiProposalNode> = Vec::new();
    let mut edges: Vec<AiProposalEdge> = Vec::new();
    let mut heading_stack: Vec<(usize, String)> = Vec::new();
    // Tracks `(indent_columns, node_temp_id)` for nested bullet lists under the current heading.
    let mut list_stack: Vec<(usize, String)> = Vec::new();
    let mut folded_details: Vec<(String, String)> = Vec::new();
    let mut root_id: Option<String> = None;

    let mut add_node =
        |label: String, summary: Option<String>, kind: &str, is_heading: bool| -> Option<String> {
            if nodes.len() >= MAX_NODES_PER_SEGMENT {
                return None;
            }
            let cleaned = format_concept_label(&label);
            if cleaned.is_empty() {
                return None;
            }
            // ML salience gate: reject code syntax, citations, generic headers, UI chrome, and filler.
            let ctx = CandidateContext {
                has_definition: summary.as_deref().is_some_and(|s| s.len() >= 12),
                is_heading,
                rake_norm: if is_heading { 0.55 } else { 0.40 },
                tfidf_norm: 0.40,
                mention_spread: 0.25,
                in_relation: false,
                focus_match: !focus_terms.is_empty()
                    && stemmed_tokens(&cleaned)
                        .iter()
                        .any(|st| focus_terms.contains(st)),
            };
            if !should_keep_concept(&cleaned, ctx) {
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
                    .map(|s| truncate_sentence(&s, limits::NODE_SUMMARY_MAX))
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
            if let Some(id) = add_node(hint.to_string(), None, "concept", true) {
                root_id = Some(id.clone());
                heading_stack.push((1, id));
            }
        }
    }

    type AddNodeFn<'a> = &'a mut dyn FnMut(String, Option<String>, &str, bool) -> Option<String>;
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
        let sentences = split_sentences_smart(&para);
        // Extract up to 4 crisp concepts from this paragraph instead of dumping raw sentences!
        let concepts = extract_prose_concepts(&sentences, None, focus_terms, 4);
        if concepts.is_empty() {
            let (label, summary) = extract_concise_item(&para);
            if let Some(nid) = add_node(label, summary, classify_concept_kind(&para), false) {
                if let Some((_, parent)) = heading_stack.last() {
                    let (rel, lbl) = detect_relation_cue(&para)
                        .map(|(r, l)| (r, Some(l.to_string())))
                        .unwrap_or((limits::HIERARCHY_RELATION, None));
                    link_edge(parent, &nid, rel, lbl);
                } else {
                    *root_id = Some(nid.clone());
                    heading_stack.push((1, nid));
                }
            }
            return;
        }
        for c in concepts {
            if let Some(nid) = add_node(c.label, c.summary.clone(), c.kind, false) {
                let (rel, lbl) = c
                    .summary
                    .as_deref()
                    .and_then(detect_relation_cue)
                    .map(|(r, l)| (r, Some(l.to_string())))
                    .unwrap_or((limits::HIERARCHY_RELATION, None));
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, rel, lbl);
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

        // 1. Markdown headings (# .. ######)
        if let Some((level, heading_text)) = parse_markdown_heading(line) {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            list_stack.clear();
            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            if let Some(nid) = add_node(heading_text.to_string(), None, "concept", true) {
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

        // 2. Indentation-preserving bullet or numbered list items!
        if let Some((indent, item_text)) = parse_indented_list_item(raw_line) {
            flush_paragraph(
                &mut paragraph_buf,
                &mut heading_stack,
                &mut root_id,
                &mut add_node,
                &mut link_edge,
            );
            while list_stack.last().is_some_and(|(ind, _)| *ind >= indent) {
                list_stack.pop();
            }

            // Researcher rule: if this bullet is a supporting explanation or ordinary example
            // rather than an independent concept, fold it into its parent node's description!
            if is_supporting_detail_for_parent(item_text) {
                let parent_tid = list_stack
                    .last()
                    .map(|(_, id)| id.clone())
                    .or_else(|| heading_stack.last().map(|(_, id)| id.clone()));
                if let Some(pid) = parent_tid {
                    folded_details.push((pid, item_text.to_string()));
                    continue;
                }
            }

            let (label, summary) = extract_concise_item(item_text);
            let kind = classify_concept_kind(item_text);
            let (rel, rel_lbl) = detect_relation_cue(item_text)
                .map(|(r, l)| (r, Some(l.to_string())))
                .unwrap_or((limits::HIERARCHY_RELATION, None));

            if let Some(nid) = add_node(label, summary, kind, false) {
                if let Some((_, parent_bullet)) = list_stack.last() {
                    link_edge(parent_bullet, &nid, rel, rel_lbl);
                } else if let Some((_, parent_heading)) = heading_stack.last() {
                    link_edge(parent_heading, &nid, rel, rel_lbl);
                } else {
                    root_id = Some(nid.clone());
                    heading_stack.push((1, nid.clone()));
                }
                list_stack.push((indent, nid));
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
            list_stack.clear();
            let kind = classify_concept_kind(def);
            let (rel, rel_lbl) = detect_relation_cue(def)
                .map(|(r, l)| (r, Some(l.to_string())))
                .unwrap_or((limits::HIERARCHY_RELATION, None));
            if let Some(nid) = add_node(term.to_string(), Some(def.to_string()), kind, false) {
                if let Some((_, parent)) = heading_stack.last() {
                    link_edge(parent, &nid, rel, rel_lbl);
                } else {
                    root_id = Some(nid.clone());
                    heading_stack.push((1, nid));
                }
            }
            continue;
        }

        // 4. Short standalone section header line
        if paragraph_buf.is_empty() && looks_like_section_header(line) {
            list_stack.clear();
            let level = if root_id.is_none() { 1 } else { 2 };
            while heading_stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
                heading_stack.pop();
            }
            if let Some(nid) = add_node(line.to_string(), None, "concept", true) {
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

    // Apply folded supporting details onto their parent nodes' descriptions.
    for (parent_tid, detail_text) in folded_details {
        if let Some(parent_node) = nodes.iter_mut().find(|n| n.temp_id == parent_tid) {
            append_to_summary(&mut parent_node.summary, &detail_text);
        }
    }

    // 5. Enrich structured graph with [[WikiLinks]] and TF-IDF semantic cross-edges
    add_wikilink_edges(text, &nodes, &mut edges);
    add_tfidf_cross_edges(&nodes, &mut edges, MAX_LOCAL_CROSS_EDGES);

    let notes = Some(format!(
        "Structured {} concepts and {} links offline (Local Engine v2).",
        nodes.len(),
        edges.len()
    ));
    AiGraphResponse {
        nodes,
        edges,
        removed_node_ids: Vec::new(),
        removed_edge_ids: Vec::new(),
        notes,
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
                weight: Some(0.75),
                props: Map::new(),
            });
        }
    }
}

fn add_tfidf_cross_edges(
    nodes: &[AiProposalNode],
    edges: &mut Vec<AiProposalEdge>,
    max_edges: usize,
) {
    if nodes.len() < 3 {
        return;
    }
    let docs: Vec<Vec<String>> = nodes
        .iter()
        .map(|n| {
            let mut text = n.label.clone();
            if let Some(s) = &n.summary {
                text.push(' ');
                text.push_str(s);
            }
            stemmed_tokens(&text)
        })
        .collect();
    let idf = build_idf(&docs);

    let mut scored: Vec<(f64, usize, usize, &'static str, String)> = Vec::new();
    for i in 1..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let a = &nodes[i].temp_id;
            let b = &nodes[j].temp_id;
            let already_linked = edges.iter().any(|e| {
                (e.source_ref == *a && e.target_ref == *b)
                    || (e.source_ref == *b && e.target_ref == *a)
            });
            if already_linked {
                continue;
            }
            let (sim, top_terms) = tfidf_cosine(&docs[i], &docs[j], &idf);
            if sim >= 0.45 && top_terms.len() >= 2 {
                let ctx = format!(
                    "{} {}",
                    nodes[i].summary.as_deref().unwrap_or(""),
                    nodes[j].summary.as_deref().unwrap_or("")
                );
                let (rel, lbl) = detect_relation_cue(&ctx)
                    .filter(|(r, _)| *r != limits::HIERARCHY_RELATION)
                    .map(|(r, l)| (r, l.to_string()))
                    .unwrap_or(("related_to", top_terms.join(", ")));
                scored.push((sim, i, j, rel, lbl));
            }
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    for (sim, i, j, rel, lbl) in scored.into_iter().take(max_edges) {
        edges.push(AiProposalEdge {
            temp_id: format!("tmp_er{}", edges.len()),
            source_ref: nodes[i].temp_id.clone(),
            target_ref: nodes[j].temp_id.clone(),
            relation: rel.to_string(),
            label: Some(lbl),
            weight: Some((sim.min(1.0) * 0.8).max(0.45)),
            props: Map::new(),
        });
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

/// Parses a bullet or numbered list item while preserving its leading indentation column count.
fn parse_indented_list_item(raw_line: &str) -> Option<(usize, &str)> {
    let mut indent = 0usize;
    let mut byte_idx = 0usize;
    for ch in raw_line.chars() {
        match ch {
            ' ' => {
                indent += 1;
                byte_idx += 1;
            }
            '\t' => {
                indent += 4;
                byte_idx += 1;
            }
            _ => break,
        }
    }
    let line = &raw_line[byte_idx..];
    for prefix in ["- ", "* ", "• ", "▪ ", "+ "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some((indent, trimmed));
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
                return Some((indent, trimmed));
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
            if (1..=6).contains(&words)
                && clean_left.chars().count() <= 56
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

/// Extract a crisp concept label + optional detail summary from a single list item or clause.
fn extract_concise_item(raw: &str) -> (String, Option<String>) {
    let cleaned = raw.trim().trim_matches('*').trim();
    if let Some((term, def)) = parse_term_definition(cleaned) {
        return (format_concept_label(term), Some(def.to_string()));
    }
    if let Some((term, def)) = mine_sentence_definition(cleaned) {
        return (term, Some(def));
    }
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    if words.len() <= 6 && cleaned.chars().count() <= 52 {
        return (format_concept_label(cleaned), None);
    }
    // Use NLP keyphrase extraction to pick the single best concept title for a long bullet!
    let sents = vec![cleaned.to_string()];
    if let Some(top) = extract_prose_concepts(&sents, None, &HashSet::new(), 1)
        .into_iter()
        .next()
    {
        return (top.label, Some(cleaned.to_string()));
    }
    let fallback =
        format_concept_label(&words.iter().take(5).copied().collect::<Vec<_>>().join(" "));
    (fallback, Some(cleaned.to_string()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::parse::parse_model_graph;
    use crate::db::model::ConceptNode;

    #[test]
    fn generates_hierarchical_graph_from_markdown_and_nested_bullets() {
        let md = "\
# Photosynthesis

## Light Reactions
- Chlorophyll: Green pigment that absorbs photons in thylakoid membranes.
  - Photosystem II: Splits water molecules and releases oxygen.
  - Photosystem I: Produces NADPH for the Calvin Cycle.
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
        assert!(proposal.nodes.len() >= 7);
        let chloro = proposal
            .nodes
            .iter()
            .find(|n| n.label == "Chlorophyll")
            .expect("Chlorophyll node");
        let ps2 = proposal
            .nodes
            .iter()
            .find(|n| n.label == "Photosystem II")
            .expect("nested bullet node");
        assert!(
            proposal
                .edges
                .iter()
                .any(|e| e.source_ref == chloro.temp_id && e.target_ref == ps2.temp_id),
            "nested bullet must attach under parent bullet Chlorophyll, not flatten to heading"
        );
        // Ordinary example bullet ("For example, RuBisCO...") should be folded into
        // Calvin Cycle's description rather than spawning a noisy child node!
        let calvin = proposal
            .nodes
            .iter()
            .find(|n| n.label == "Calvin Cycle")
            .expect("Calvin Cycle node");
        assert!(
            calvin
                .summary
                .as_deref()
                .is_some_and(|s| s.contains("RuBisCO")),
            "expected ordinary example to be folded into parent summary, got: {:?}",
            calvin.summary
        );

        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("local proposal passes strict schema validation");
    }

    #[test]
    fn generates_clustered_semantic_graph_from_unstructured_prose() {
        let prose = "\
Modern Transformers use self-attention to model long-range dependencies across sequences. \
Unlike RNNs, Transformers process tokens in parallel, which accelerates training on GPUs. \
Self-attention computes query, key, and value projections for every token. \
Positional encoding injects token order information and enables sequence awareness. \
Layer normalization stabilizes gradients and improves convergence speed. \
Vanishing gradients are a core limitation that causes slow learning in deep RNNs. \
FlashAttention optimizes memory bandwidth and reduces GPU HBM traffic during training.";

        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("33333333-3333-4333-8333-333333333333".to_string()),
                title: Some("Transformer Architecture".to_string()),
                text: prose.to_string(),
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        assert!(
            (6..=20).contains(&proposal.nodes.len()),
            "expected concise high-signal concept count, got {}",
            proposal.nodes.len()
        );
        // Every node label should be a crisp concept phrase, never a raw truncated sentence!
        for node in &proposal.nodes {
            assert!(
                node.label.split_whitespace().count() <= 6,
                "label too verbose: {:?}",
                node.label
            );
        }
        // Should have both hierarchical clustering (`parent_of`) and typed semantic edges!
        assert!(proposal.edges.iter().any(|e| e.relation == "parent_of"));
        assert!(proposal
            .edges
            .iter()
            .any(|e| e.relation != "parent_of" && e.label.is_some()));

        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("prose proposal passes strict schema validation");
    }

    #[test]
    fn local_assist_finds_relations_simplifies_near_duplicates_and_improves_semantically() {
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
                    "Self-attention weights neural sequence tokens and improves context modeling",
                ),
                mk(
                    &n2,
                    "Neural Sequence Encoder",
                    "Encodes sequence tokens using Transformer Attention layers",
                ),
                // Near-duplicate plural form!
                mk(&n3, "Transformer Attentions", "Short dup"),
                mk(&n4, "Tokenizer", "Splits text into subword tokens"),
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

    #[test]
    fn filters_code_lines_and_ocr_junk_from_linked_list_slide_and_keeps_real_concepts() {
        // Reproduces the exact Linked List C code screenshot OCR output.
        let slide = "\
# Linked list
## Insertion
the beginning
the End
#include <stdio.h>
#include <stdlib.h>
struct node {
int data
struct node *next
};
int main() {
struct node *head = malloc(sizeof(struct node));
struct node *ptr = malloc(sizeof(struct node));
struct node *newNode = malloc(sizeof(struct node));
head = newNo de
ptr = head
while (ptr != NULL) {
= NULL) {
printf(\"%d \", ptr
ptr = ptr
}
";
        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("44444444-4444-4444-8444-444444444444".to_string()),
                title: Some("Linked List Slide".to_string()),
                text: slide.to_string(),
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        let labels: Vec<&str> = proposal.nodes.iter().map(|n| n.label.as_str()).collect();

        // Real concepts MUST be kept!
        assert!(
            labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("linked list")),
            "expected Linked List in {labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("insertion")),
            "expected Insertion in {labels:?}"
        );
        assert!(
            labels.contains(&"Node Structure"),
            "expected distilled Node Structure in {labels:?}"
        );
        assert!(
            labels.contains(&"Dynamic Memory Allocation"),
            "expected distilled Dynamic Memory Allocation in {labels:?}"
        );
        assert!(
            labels.contains(&"List Traversal"),
            "expected distilled List Traversal in {labels:?}"
        );

        // Raw C code syntax, OCR garbage, and vague fragments MUST NOT pollute the graph!
        for forbidden in [
            "#include",
            "malloc",
            "printf",
            "while (",
            "= NULL",
            "int main",
            "int data",
            "ptr =",
            "newNo de",
            "the beginning",
            "the End",
        ] {
            assert!(
                !labels.iter().any(|l| l
                    .to_ascii_lowercase()
                    .contains(&forbidden.to_ascii_lowercase())),
                "forbidden code/junk node {forbidden:?} leaked into {labels:?}"
            );
        }

        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("ML-filtered slide proposal passes strict schema");
    }

    #[test]
    fn filters_academic_citations_generic_headers_and_video_filler() {
        let doc = "\
# Transformer Architecture
## Introduction
## Overview
- Multi-Head Attention: Projects queries, keys, and values across parallel subspaces.
- Positional Encoding: Injects sequence order information into token embeddings.
- Vaswani et al. 2017
- Fig. 3.2
- arXiv:2305.10403
- Privacy Policy
- Click Here
- Subscribe
- 0:45 / 12:30
- good idea
- many people
## References
## Conclusion
";
        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("55555555-5555-4555-8555-555555555555".to_string()),
                title: Some("Attention Paper".to_string()),
                text: doc.to_string(),
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        let labels: Vec<&str> = proposal.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(
            labels.contains(&"Transformer Architecture"),
            "got {labels:?}"
        );
        assert!(labels.contains(&"Multi-Head Attention"), "got {labels:?}");
        assert!(labels.contains(&"Positional Encoding"), "got {labels:?}");

        for junk in [
            "Introduction",
            "Overview",
            "References",
            "Conclusion",
            "Vaswani",
            "Fig. 3.2",
            "arXiv",
            "Privacy Policy",
            "Click Here",
            "Subscribe",
            "0:45",
            "good idea",
            "many people",
        ] {
            assert!(
                !labels
                    .iter()
                    .any(|l| l.to_ascii_lowercase().contains(&junk.to_ascii_lowercase())),
                "junk node {junk:?} leaked into {labels:?}"
            );
        }
    }

    #[test]
    fn end_to_end_academic_pdf_extraction_produces_clean_student_knowledge_graph() {
        let pdf_bytes = crate::extract::sample_pdf(&[
            "Published as a conference paper at ICLR 2024\n\
             author@stanford.edu\n\
             1. Attention Mechanisms\n\
             Definition 1.1 (Scaled Dot-Product Attention): Computes attention weights from query and key dot products [1].",
            "2. Multi-Head Attention\n\
             Multi-Head Attention projects queries, keys, and values into parallel subspaces (Vaswani et al., 2017).\n\
             Positional Encoding injects token order information and enables sequence awareness.\n\
             References\n\
             [1] Vaswani et al. Attention Is All You Need.",
        ]);

        let (extracted, blocks) = crate::extract::extract_pdf(&pdf_bytes).unwrap();
        assert!(!blocks.is_empty());
        assert!(
            !extracted.contains("Attention Is All You Need"),
            "References should be cut off during PDF extraction"
        );

        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("66666666-6666-4666-8666-666666666666".to_string()),
                title: Some("Attention Paper".to_string()),
                text: extracted,
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        let labels: Vec<&str> = proposal.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(
            labels.iter().any(|l| l.contains("Attention")),
            "expected Attention concepts in {labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|l| l.contains("Scaled Dot-Product Attention")),
            "expected Definition callout concept in {labels:?}"
        );
        for junk in ["ICLR 2024", "author@stanford.edu", "Vaswani", "References"] {
            assert!(
                !labels
                    .iter()
                    .any(|l| l.to_ascii_lowercase().contains(&junk.to_ascii_lowercase())),
                "academic PDF boilerplate {junk:?} leaked into {labels:?}"
            );
        }
        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("academic PDF graph passes strict schema");
    }

    #[test]
    fn researcher_benchmark_merges_abbreviations_folds_details_and_grounds_descriptions() {
        // Document with duplicate acronym/full-form, supporting explanation bullets, and empty headings.
        let doc = "\
# Deep Learning Architectures

## Convolutional Neural Network (CNN)
- CNN: Extracts spatial hierarchies from images using learnable filters.
- This allows parameter sharing and translation equivariance across the image.
- For example, early layers detect edges while deeper layers detect shapes.

## Transformer Architecture
- Self-Attention: Relates all positions in a sequence to compute contextual representations.
- Positional Encoding: Injects token order information into embeddings.
- Unlike RNNs, Self-Attention enables parallel training across sequence positions.
";
        let (proposal, warnings) = generate_local_graph(
            &[LocalSegment {
                source_id: Some("77777777-7777-4777-8777-777777777777".to_string()),
                title: Some("Deep Learning Notes".to_string()),
                text: doc.to_string(),
            }],
            None,
        )
        .unwrap();

        assert!(warnings.is_empty());
        let labels: Vec<&str> = proposal.nodes.iter().map(|n| n.label.as_str()).collect();

        // 1. Abbreviation & full-form ("Convolutional Neural Network (CNN)" + "CNN") MUST merge into 1 node!
        let cnn_count = labels
            .iter()
            .filter(|l| {
                l.to_ascii_lowercase().contains("cnn")
                    || l.to_ascii_lowercase().contains("convolutional")
            })
            .count();
        assert_eq!(
            cnn_count, 1,
            "CNN and Convolutional Neural Network must be consolidated into 1 node, got: {labels:?}"
        );

        // 2. Supporting explanation ("This allows...") and ordinary example ("For example...")
        //    MUST be folded into the CNN node's description, not turned into separate nodes!
        let cnn_node = proposal
            .nodes
            .iter()
            .find(|n| n.label.to_ascii_lowercase().contains("convolutional"))
            .expect("merged CNN node");
        let cnn_sum = cnn_node.summary.as_deref().unwrap_or("");
        assert!(
            cnn_sum.contains("parameter sharing") && cnn_sum.contains("early layers"),
            "supporting details should be preserved inside CNN summary: {cnn_sum:?}"
        );
        assert!(
            proposal.nodes.len() <= 7,
            "graph should stay concise and high-signal, got {} nodes: {labels:?}",
            proposal.nodes.len()
        );

        // 3. Every title is concise (never a full sentence) and valid against strict schema.
        for node in &proposal.nodes {
            assert!(
                node.label.split_whitespace().count() <= 6,
                "title too verbose: {:?}",
                node.label
            );
        }
        let serialized = serde_json::to_string(&proposal).unwrap();
        parse_model_graph(&serialized).expect("benchmark graph passes strict schema");
    }
}
