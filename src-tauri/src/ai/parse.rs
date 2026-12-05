//! Host-side check for model text. Mirrors `parseModelGraphText` in
//! `src/contracts/ai.ts`: strip one fence, reject non-JSON, reject extra fields.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::db::ids::check_uuid;
use crate::db::jsonutil::{check_props, check_source_ids};
use crate::error::AppError;
use crate::limits::{self, char_len};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiProposalNode {
    pub temp_id: String,
    pub label: String,
    #[serde(default)]
    pub summary: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub props: Map<String, Value>,
    #[serde(default)]
    pub source_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiProposalEdge {
    pub temp_id: String,
    pub source_ref: String,
    pub target_ref: String,
    pub relation: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default)]
    pub props: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiGraphResponse {
    pub nodes: Vec<AiProposalNode>,
    pub edges: Vec<AiProposalEdge>,
    #[serde(default)]
    pub removed_node_ids: Vec<String>,
    #[serde(default)]
    pub removed_edge_ids: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Strip one markdown fence, parse JSON, and reject anything the contract rejects.
pub fn parse_model_graph(text: &str) -> Result<AiGraphResponse, AppError> {
    let stripped = strip_markdown_fence(text);
    let mut graph: AiGraphResponse = serde_json::from_str(stripped).map_err(|err| {
        let mut message = format!("invalid graph JSON: {err}");
        if char_len(&message) > 500 {
            message = message.chars().take(500).collect();
        }
        AppError::validation(message)
    })?;
    validate_graph(&mut graph)?;
    Ok(graph)
}

/// Same fence rule as `stripMarkdownFence` in `src/contracts/ai.ts`.
pub fn strip_markdown_fence(text: &str) -> &str {
    let trimmed = text.trim();
    let Some(without_open) = trimmed.strip_prefix("```") else {
        return trimmed;
    };
    let Some(newline) = without_open.find('\n') else {
        return trimmed;
    };
    let language = without_open[..newline].trim().to_ascii_lowercase();
    if !language.is_empty() && language != "json" {
        return trimmed;
    }
    let mut body = &without_open[newline + 1..];
    if let Some(stripped) = body.strip_suffix("```") {
        body = stripped;
    }
    body.trim()
}

fn validate_graph(graph: &mut AiGraphResponse) -> Result<(), AppError> {
    if graph.nodes.len() > limits::MAX_PROPOSAL_NODES {
        return Err(AppError::validation(format!(
            "a proposal has at most {} nodes",
            limits::MAX_PROPOSAL_NODES
        )));
    }
    if graph.edges.len() > limits::MAX_PROPOSAL_EDGES {
        return Err(AppError::validation(format!(
            "a proposal has at most {} edges",
            limits::MAX_PROPOSAL_EDGES
        )));
    }
    if graph.removed_node_ids.len() > limits::MAX_PROPOSAL_NODES {
        return Err(AppError::validation(format!(
            "removedNodeIds accepts at most {} ids",
            limits::MAX_PROPOSAL_NODES
        )));
    }
    if graph.removed_edge_ids.len() > limits::MAX_PROPOSAL_EDGES {
        return Err(AppError::validation(format!(
            "removedEdgeIds accepts at most {} ids",
            limits::MAX_PROPOSAL_EDGES
        )));
    }
    if let Some(notes) = &graph.notes {
        if char_len(notes) > limits::AI_NOTES_MAX {
            return Err(AppError::validation(format!(
                "notes must be at most {} characters",
                limits::AI_NOTES_MAX
            )));
        }
    }

    let mut node_temp_ids = HashSet::new();
    for node in &mut graph.nodes {
        node.label = normalize_node_label(&node.label)?;
        if let Some(summary) = &node.summary {
            if char_len(summary) > limits::NODE_SUMMARY_MAX {
                return Err(AppError::validation(format!(
                    "summary must be at most {} characters",
                    limits::NODE_SUMMARY_MAX
                )));
            }
        }
        if !limits::NODE_KINDS.contains(&node.kind.as_str()) {
            return Err(AppError::validation(format!(
                "unknown node kind {}",
                node.kind
            )));
        }
        check_props(&node.props)?;
        check_source_ids(&node.source_ids)?;
        if !is_temp_id(&node.temp_id) {
            return Err(AppError::validation(format!(
                "invalid node tempId {}",
                node.temp_id
            )));
        }
        if !node_temp_ids.insert(node.temp_id.clone()) {
            return Err(AppError::validation(format!(
                "Duplicate node tempId {}",
                node.temp_id
            )));
        }
    }

    let mut edge_temp_ids = HashSet::new();
    let mut identity = HashSet::new();
    for edge in &mut graph.edges {
        if let Some(label) = &edge.label {
            if char_len(label) > limits::EDGE_LABEL_MAX {
                return Err(AppError::validation(format!(
                    "edge label must be at most {} characters",
                    limits::EDGE_LABEL_MAX
                )));
            }
        }
        if let Some(weight) = edge.weight {
            if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
                return Err(AppError::validation(
                    "edge weight must be a finite number from 0 through 1",
                ));
            }
        }
        if !limits::RELATION_KINDS.contains(&edge.relation.as_str()) {
            return Err(AppError::validation(format!(
                "unknown relation {}",
                edge.relation
            )));
        }
        check_props(&edge.props)?;
        if !is_temp_id(&edge.temp_id) {
            return Err(AppError::validation(format!(
                "invalid edge tempId {}",
                edge.temp_id
            )));
        }
        if edge_temp_ids.contains(&edge.temp_id) || node_temp_ids.contains(&edge.temp_id) {
            return Err(AppError::validation(format!(
                "Duplicate tempId {}",
                edge.temp_id
            )));
        }
        edge_temp_ids.insert(edge.temp_id.clone());
        if edge.source_ref == edge.target_ref {
            return Err(AppError::validation(
                "Proposal edges cannot connect a node to itself",
            ));
        }
        check_ref(&edge.source_ref, &node_temp_ids)?;
        check_ref(&edge.target_ref, &node_temp_ids)?;
        let key = format!(
            "{}\0{}\0{}",
            edge.source_ref, edge.target_ref, edge.relation
        );
        if !identity.insert(key) {
            return Err(AppError::validation("Duplicate proposal edge"));
        }
    }

    for id in graph
        .removed_node_ids
        .iter()
        .chain(graph.removed_edge_ids.iter())
    {
        check_uuid(id, "removed id")?;
    }
    Ok(())
}

fn normalize_node_label(label: &str) -> Result<String, AppError> {
    let trimmed = label.trim();
    if trimmed.is_empty() || char_len(trimmed) > limits::NODE_LABEL_MAX {
        return Err(AppError::validation(format!(
            "label must be 1 to {} characters",
            limits::NODE_LABEL_MAX
        )));
    }
    Ok(trimmed.to_string())
}

fn is_temp_id(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("tmp_") else {
        return false;
    };
    let len = rest.chars().count();
    (1..=64).contains(&len)
        && rest
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn check_ref(value: &str, node_temp_ids: &HashSet<String>) -> Result<(), AppError> {
    if value.starts_with("tmp_") {
        if !node_temp_ids.contains(value) {
            return Err(AppError::validation(format!("Unknown temp id {value}")));
        }
        return Ok(());
    }
    check_uuid(value, "edge ref")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .expect("fixture")
    }

    #[test]
    fn parses_the_shared_fixture() {
        let graph = parse_model_graph(&fixture()).expect("valid");
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges[0].relation, "parent_of");
        assert_eq!(graph.nodes[0].temp_id, "tmp_photosynthesis");
        let json = serde_json::to_value(&graph).expect("serialize");
        assert!(json.get("apiKey").is_none());
        assert!(json["nodes"][0].get("position").is_none());
        let again = parse_model_graph(&json.to_string()).expect("round trip");
        assert_eq!(again, graph);
    }

    #[test]
    fn strips_a_json_fence_before_parsing() {
        let fenced = format!("```json\n{}\n```", fixture());
        let graph = parse_model_graph(&fenced).expect("fenced");
        assert_eq!(graph.nodes.len(), 2);
    }

    #[test]
    fn rejects_a_position_field() {
        let mut value: Value = serde_json::from_str(&fixture()).unwrap();
        value["nodes"][0]["position"] = serde_json::json!({ "x": 1, "y": 2 });
        let err = parse_model_graph(&value.to_string()).unwrap_err();
        assert_eq!(err.code, crate::error::AppErrorCode::Validation);
        assert!(err.message.contains("position"));
        let wire = err.to_invoke_string();
        assert!(wire.contains("\"code\":\"validation\""));
        assert!(!wire.contains("apiKey"));
    }

    #[test]
    fn rejects_an_unknown_temp_id() {
        let mut value: Value = serde_json::from_str(&fixture()).unwrap();
        value["edges"][0]["targetRef"] = Value::String("tmp_missing".to_string());
        let err = parse_model_graph(&value.to_string()).unwrap_err();
        assert!(err.message.contains("Unknown temp id tmp_missing"));
    }

    #[test]
    fn rejects_prose_and_a_non_json_fence() {
        assert!(parse_model_graph("not a graph").is_err());
        let fenced = format!("```python\n{}\n```", fixture());
        assert!(parse_model_graph(&fenced).is_err());
    }

    #[test]
    fn rejects_a_self_edge_and_a_duplicate_temp_id() {
        let mut value: Value = serde_json::from_str(&fixture()).unwrap();
        value["edges"][0]["targetRef"] = value["edges"][0]["sourceRef"].clone();
        let err = parse_model_graph(&value.to_string()).unwrap_err();
        assert!(err.message.contains("itself"));

        let mut dup: Value = serde_json::from_str(&fixture()).unwrap();
        dup["nodes"][1]["tempId"] = dup["nodes"][0]["tempId"].clone();
        let err = parse_model_graph(&dup.to_string()).unwrap_err();
        assert!(err.message.contains("Duplicate node tempId"));
    }

    #[test]
    fn trims_node_labels_and_rejects_a_blank_label() {
        let mut value: Value = serde_json::from_str(&fixture()).unwrap();
        value["nodes"][0]["label"] = Value::String("  Light  ".to_string());
        let graph = parse_model_graph(&value.to_string()).unwrap();
        assert_eq!(graph.nodes[0].label, "Light");

        value["nodes"][0]["label"] = Value::String("   ".to_string());
        assert!(parse_model_graph(&value.to_string()).is_err());
    }
}
