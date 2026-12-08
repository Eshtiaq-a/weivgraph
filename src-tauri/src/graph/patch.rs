use serde::Deserialize;
use serde_json::{Map, Value};

use crate::db::ids::check_uuid;
use crate::db::jsonutil::check_props;
use crate::db::model::{ConceptNode, KnowledgeGraph, LayoutPosition, RelationEdge};
use crate::error::AppError;
use crate::limits::{self, char_len};

use super::validate::{self, normalize_label};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GraphPatch {
    pub project_id: String,
    pub base_revision: i64,
    pub ops: Vec<GraphPatchOp>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum GraphPatchOp {
    CreateNode {
        node: ConceptNode,
    },
    UpdateNode {
        #[serde(rename = "nodeId")]
        node_id: String,
        patch: Value,
    },
    DeleteNode {
        #[serde(rename = "nodeId")]
        node_id: String,
    },
    CreateEdge {
        edge: RelationEdge,
    },
    UpdateEdge {
        #[serde(rename = "edgeId")]
        edge_id: String,
        patch: Value,
    },
    DeleteEdge {
        #[serde(rename = "edgeId")]
        edge_id: String,
    },
    SetLayout {
        layout: LayoutPosition,
    },
    DeleteLayout {
        #[serde(rename = "nodeId")]
        node_id: String,
        #[serde(rename = "viewMode")]
        view_mode: String,
    },
}

pub fn prepare(patch: &GraphPatch) -> Result<(), AppError> {
    check_uuid(&patch.project_id, "projectId")?;
    if patch.base_revision < 0 {
        return Err(AppError::validation("baseRevision must be >= 0"));
    }
    if patch.ops.is_empty() || patch.ops.len() > limits::MAX_PATCH_OPS {
        return Err(AppError::validation(format!(
            "a patch has 1 to {} ops",
            limits::MAX_PATCH_OPS
        )));
    }
    Ok(())
}

pub fn apply_ops(
    graph: &mut KnowledgeGraph,
    ops: &[GraphPatchOp],
    now: &str,
) -> Result<(), AppError> {
    for op in ops {
        apply_op(graph, op, now)?;
    }
    Ok(())
}

fn apply_op(graph: &mut KnowledgeGraph, op: &GraphPatchOp, now: &str) -> Result<(), AppError> {
    match op {
        GraphPatchOp::CreateNode { node } => {
            let mut node = node.clone();
            validate::normalize_node(&mut node, &graph.project_id)?;
            if graph.nodes.iter().any(|existing| existing.id == node.id) {
                return Err(AppError::conflict("node id already exists"));
            }
            graph.nodes.push(node);
        }
        GraphPatchOp::UpdateNode { node_id, patch } => {
            check_uuid(node_id, "nodeId")?;
            let changes = parse_node_patch(patch)?;
            let node = graph
                .nodes
                .iter_mut()
                .find(|node| node.id == *node_id)
                .ok_or_else(|| AppError::not_found("node not found"))?;
            if let Some(label) = changes.label {
                node.label = label;
            }
            if let Some(summary) = changes.summary {
                node.summary = summary;
            }
            if let Some(kind) = changes.kind {
                node.kind = kind;
            }
            if let Some(props) = changes.props {
                node.props = props;
            }
            node.updated_at = now.to_string();
        }
        GraphPatchOp::DeleteNode { node_id } => {
            check_uuid(node_id, "nodeId")?;
            let before = graph.nodes.len();
            graph.nodes.retain(|node| node.id != *node_id);
            if graph.nodes.len() == before {
                return Err(AppError::not_found("node not found"));
            }
            graph
                .edges
                .retain(|edge| edge.source_node_id != *node_id && edge.target_node_id != *node_id);
            graph.layouts.retain(|layout| layout.node_id != *node_id);
        }
        GraphPatchOp::CreateEdge { edge } => {
            let mut edge = edge.clone();
            validate::normalize_edge(&mut edge, &graph.project_id)?;
            if graph.edges.iter().any(|existing| existing.id == edge.id) {
                return Err(AppError::conflict("edge id already exists"));
            }
            if !graph
                .nodes
                .iter()
                .any(|node| node.id == edge.source_node_id)
                || !graph
                    .nodes
                    .iter()
                    .any(|node| node.id == edge.target_node_id)
            {
                return Err(AppError::invariant("Edge endpoint is not in the graph"));
            }
            graph.edges.push(edge);
        }
        GraphPatchOp::UpdateEdge { edge_id, patch } => {
            check_uuid(edge_id, "edgeId")?;
            let changes = parse_edge_patch(patch)?;
            let edge = graph
                .edges
                .iter_mut()
                .find(|edge| edge.id == *edge_id)
                .ok_or_else(|| AppError::not_found("edge not found"))?;
            if let Some(relation) = changes.relation {
                edge.relation = relation;
            }
            if let Some(label) = changes.label {
                edge.label = label;
            }
            if let Some(weight) = changes.weight {
                edge.weight = weight;
            }
            if let Some(props) = changes.props {
                edge.props = props;
            }
            edge.updated_at = now.to_string();
        }
        GraphPatchOp::DeleteEdge { edge_id } => {
            check_uuid(edge_id, "edgeId")?;
            let before = graph.edges.len();
            graph.edges.retain(|edge| edge.id != *edge_id);
            if graph.edges.len() == before {
                return Err(AppError::not_found("edge not found"));
            }
        }
        GraphPatchOp::SetLayout { layout } => {
            let mut layout = layout.clone();
            validate::normalize_layout(&mut layout)?;
            if !graph.nodes.iter().any(|node| node.id == layout.node_id) {
                return Err(AppError::invariant("Layout refers to a missing node"));
            }
            if let Some(existing) = graph.layouts.iter_mut().find(|existing| {
                existing.node_id == layout.node_id && existing.view_mode == layout.view_mode
            }) {
                *existing = layout;
            } else {
                graph.layouts.push(layout);
            }
        }
        GraphPatchOp::DeleteLayout { node_id, view_mode } => {
            check_uuid(node_id, "nodeId")?;
            if !limits::VIEW_MODES.contains(&view_mode.as_str()) {
                return Err(AppError::validation("unknown view mode"));
            }
            let before = graph.layouts.len();
            graph
                .layouts
                .retain(|layout| layout.node_id != *node_id || layout.view_mode != *view_mode);
            if graph.layouts.len() == before {
                return Err(AppError::not_found("layout not found"));
            }
        }
    }
    Ok(())
}

struct NodeChanges {
    label: Option<String>,
    summary: Option<Option<String>>,
    kind: Option<String>,
    props: Option<Map<String, Value>>,
}

struct EdgeChanges {
    relation: Option<String>,
    label: Option<Option<String>>,
    weight: Option<Option<f64>>,
    props: Option<Map<String, Value>>,
}

fn parse_node_patch(value: &Value) -> Result<NodeChanges, AppError> {
    let obj = object_patch(value, "node patch")?;
    reject_unknown(obj, &["label", "summary", "kind", "props"], "node patch")?;
    let mut changes = NodeChanges {
        label: None,
        summary: None,
        kind: None,
        props: None,
    };
    if let Some(raw) = obj.get("label") {
        let label = raw
            .as_str()
            .ok_or_else(|| AppError::validation("label must be a string"))?;
        changes.label = Some(normalize_label(label)?);
    }
    if let Some(raw) = obj.get("summary") {
        changes.summary = Some(parse_optional_string(
            raw,
            "summary",
            limits::NODE_SUMMARY_MAX,
        )?);
    }
    if let Some(raw) = obj.get("kind") {
        let kind = raw
            .as_str()
            .ok_or_else(|| AppError::validation("kind must be a string"))?;
        if !limits::NODE_KINDS.contains(&kind) {
            return Err(AppError::validation("unknown node kind"));
        }
        changes.kind = Some(kind.to_string());
    }
    if let Some(raw) = obj.get("props") {
        changes.props = Some(parse_props(raw)?);
    }
    Ok(changes)
}

fn parse_edge_patch(value: &Value) -> Result<EdgeChanges, AppError> {
    let obj = object_patch(value, "edge patch")?;
    reject_unknown(obj, &["relation", "label", "weight", "props"], "edge patch")?;
    let mut changes = EdgeChanges {
        relation: None,
        label: None,
        weight: None,
        props: None,
    };
    if let Some(raw) = obj.get("relation") {
        let relation = raw
            .as_str()
            .ok_or_else(|| AppError::validation("relation must be a string"))?;
        if !limits::RELATION_KINDS.contains(&relation) {
            return Err(AppError::validation("unknown relation"));
        }
        changes.relation = Some(relation.to_string());
    }
    if let Some(raw) = obj.get("label") {
        changes.label = Some(parse_optional_string(raw, "label", limits::EDGE_LABEL_MAX)?);
    }
    if let Some(raw) = obj.get("weight") {
        changes.weight = Some(parse_weight(raw)?);
    }
    if let Some(raw) = obj.get("props") {
        changes.props = Some(parse_props(raw)?);
    }
    Ok(changes)
}

fn object_patch<'a>(value: &'a Value, name: &str) -> Result<&'a Map<String, Value>, AppError> {
    let obj = value
        .as_object()
        .ok_or_else(|| AppError::validation(format!("{name} must be an object")))?;
    if obj.is_empty() {
        return Err(AppError::validation(format!(
            "{} is empty",
            if name.starts_with("node") {
                "Node patch"
            } else {
                "Edge patch"
            }
        )));
    }
    Ok(obj)
}

fn reject_unknown(obj: &Map<String, Value>, allowed: &[&str], name: &str) -> Result<(), AppError> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(AppError::validation(format!("unknown {name} field {key}")));
        }
    }
    Ok(())
}

fn parse_optional_string(
    value: &Value,
    field: &str,
    max: usize,
) -> Result<Option<String>, AppError> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) => {
            if char_len(text) > max {
                return Err(AppError::validation(format!("{field} is too long")));
            }
            Ok(Some(text.clone()))
        }
        _ => Err(AppError::validation(format!(
            "{field} must be a string or null"
        ))),
    }
}

fn parse_weight(value: &Value) -> Result<Option<f64>, AppError> {
    match value {
        Value::Null => Ok(None),
        Value::Number(number) => {
            let weight = number
                .as_f64()
                .ok_or_else(|| AppError::validation("weight must be between 0 and 1"))?;
            if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
                return Err(AppError::validation("weight must be between 0 and 1"));
            }
            Ok(Some(weight))
        }
        _ => Err(AppError::validation("weight must be a number or null")),
    }
}

fn parse_props(value: &Value) -> Result<Map<String, Value>, AppError> {
    let props = value
        .as_object()
        .cloned()
        .ok_or_else(|| AppError::validation("props must be an object"))?;
    check_props(&props)?;
    Ok(props)
}
