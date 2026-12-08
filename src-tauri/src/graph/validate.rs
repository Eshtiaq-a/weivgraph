use std::collections::{HashMap, HashSet};

use crate::db::ids::check_uuid;
use crate::db::jsonutil::{check_props, check_source_ids};
use crate::db::model::{ConceptNode, KnowledgeGraph, LayoutPosition, RelationEdge};
use crate::db::time::parse_timestamp;
use crate::error::AppError;
use crate::limits::{self, char_len};

pub fn validate_graph(graph: &KnowledgeGraph) -> Result<(), AppError> {
    check_uuid(&graph.project_id, "projectId")?;
    if graph.revision < 0 {
        return Err(AppError::validation("revision must be >= 0"));
    }
    if graph.nodes.len() > limits::MAX_NODES_PER_GRAPH {
        return Err(AppError::validation(format!(
            "a graph has at most {} nodes",
            limits::MAX_NODES_PER_GRAPH
        )));
    }
    if graph.edges.len() > limits::MAX_EDGES_PER_GRAPH {
        return Err(AppError::validation(format!(
            "a graph has at most {} edges",
            limits::MAX_EDGES_PER_GRAPH
        )));
    }
    if graph.layouts.len() > limits::MAX_LAYOUTS_PER_GRAPH {
        return Err(AppError::validation(format!(
            "a graph has at most {} layouts",
            limits::MAX_LAYOUTS_PER_GRAPH
        )));
    }

    let mut node_ids = HashSet::new();
    for node in &graph.nodes {
        normalize_node_shape(node, &graph.project_id)?;
        if !node_ids.insert(node.id.clone()) {
            return Err(AppError::invariant(format!(
                "Duplicate node id {}",
                node.id
            )));
        }
    }

    let mut edge_ids = HashSet::new();
    let mut edge_identity = HashSet::new();
    let mut incoming_parents: HashMap<String, usize> = HashMap::new();
    let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();

    for edge in &graph.edges {
        normalize_edge_shape(edge, &graph.project_id)?;
        if !edge_ids.insert(edge.id.clone()) {
            return Err(AppError::invariant(format!(
                "Duplicate edge id {}",
                edge.id
            )));
        }
        if !node_ids.contains(&edge.source_node_id) || !node_ids.contains(&edge.target_node_id) {
            return Err(AppError::invariant("Edge endpoint is not in the graph"));
        }
        let identity = format!(
            "{}\0{}\0{}",
            edge.source_node_id, edge.target_node_id, edge.relation
        );
        if !edge_identity.insert(identity) {
            return Err(AppError::invariant(
                "Duplicate edge for the same endpoints and relation",
            ));
        }
        if edge.relation == limits::HIERARCHY_RELATION {
            *incoming_parents
                .entry(edge.target_node_id.clone())
                .or_default() += 1;
            children_by_parent
                .entry(edge.source_node_id.clone())
                .or_default()
                .push(edge.target_node_id.clone());
        }
    }

    for (node_id, count) in &incoming_parents {
        if *count > 1 {
            return Err(AppError::invariant(format!(
                "Node {node_id} has more than one {} parent",
                limits::HIERARCHY_RELATION
            )));
        }
    }
    if has_hierarchy_cycle(&children_by_parent) {
        return Err(AppError::invariant(format!(
            "{} edges must be acyclic",
            limits::HIERARCHY_RELATION
        )));
    }

    let mut layout_keys = HashSet::new();
    for layout in &graph.layouts {
        normalize_layout_shape(layout)?;
        if !node_ids.contains(&layout.node_id) {
            return Err(AppError::invariant("Layout refers to a missing node"));
        }
        let key = format!("{}\0{}", layout.node_id, layout.view_mode);
        if !layout_keys.insert(key) {
            return Err(AppError::invariant(
                "Duplicate layout for the same node and view",
            ));
        }
    }
    Ok(())
}

pub fn normalize_node(node: &mut ConceptNode, project_id: &str) -> Result<(), AppError> {
    node.label = normalize_label(&node.label)?;
    normalize_node_shape(node, project_id)
}

pub fn normalize_edge(edge: &mut RelationEdge, project_id: &str) -> Result<(), AppError> {
    normalize_edge_shape(edge, project_id)
}

pub fn normalize_layout(layout: &mut LayoutPosition) -> Result<(), AppError> {
    normalize_layout_shape(layout)
}

fn normalize_node_shape(node: &ConceptNode, project_id: &str) -> Result<(), AppError> {
    check_uuid(&node.id, "node id")?;
    check_uuid(&node.project_id, "node projectId")?;
    if node.project_id != project_id {
        return Err(AppError::invariant(
            "Node projectId does not match the graph",
        ));
    }
    let label_len = char_len(node.label.trim());
    if node.label != node.label.trim() || !(1..=limits::NODE_LABEL_MAX).contains(&label_len) {
        return Err(AppError::validation("label must be 1 to 200 characters"));
    }
    if let Some(summary) = &node.summary {
        if char_len(summary) > limits::NODE_SUMMARY_MAX {
            return Err(AppError::validation("summary is too long"));
        }
    }
    if !limits::NODE_KINDS.contains(&node.kind.as_str()) {
        return Err(AppError::validation("unknown node kind"));
    }
    check_props(&node.props)?;
    check_source_ids(&node.source_ids)?;
    if !limits::ORIGINS.contains(&node.origin.as_str()) {
        return Err(AppError::validation("unknown origin"));
    }
    parse_timestamp(&node.created_at)?;
    parse_timestamp(&node.updated_at)?;
    Ok(())
}

fn normalize_edge_shape(edge: &RelationEdge, project_id: &str) -> Result<(), AppError> {
    check_uuid(&edge.id, "edge id")?;
    check_uuid(&edge.project_id, "edge projectId")?;
    check_uuid(&edge.source_node_id, "sourceNodeId")?;
    check_uuid(&edge.target_node_id, "targetNodeId")?;
    if edge.project_id != project_id {
        return Err(AppError::invariant(
            "Edge projectId does not match the graph",
        ));
    }
    if edge.source_node_id == edge.target_node_id {
        return Err(AppError::invariant("Self-edges are not allowed"));
    }
    if !limits::RELATION_KINDS.contains(&edge.relation.as_str()) {
        return Err(AppError::validation("unknown relation"));
    }
    if char_len(&edge.relation) > 64 {
        return Err(AppError::validation("relation must be 1 to 64 characters"));
    }
    if let Some(label) = &edge.label {
        if char_len(label) > limits::EDGE_LABEL_MAX {
            return Err(AppError::validation("edge label is too long"));
        }
    }
    if let Some(weight) = edge.weight {
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(AppError::validation("weight must be between 0 and 1"));
        }
    }
    check_props(&edge.props)?;
    check_source_ids(&edge.source_ids)?;
    if !limits::ORIGINS.contains(&edge.origin.as_str()) {
        return Err(AppError::validation("unknown origin"));
    }
    parse_timestamp(&edge.created_at)?;
    parse_timestamp(&edge.updated_at)?;
    Ok(())
}

fn normalize_layout_shape(layout: &LayoutPosition) -> Result<(), AppError> {
    check_uuid(&layout.node_id, "nodeId")?;
    if !limits::VIEW_MODES.contains(&layout.view_mode.as_str()) {
        return Err(AppError::validation("unknown view mode"));
    }
    if !layout.x.is_finite() || !layout.y.is_finite() {
        return Err(AppError::validation("layout position must be finite"));
    }
    if let Some(width) = layout.width {
        if !width.is_finite() || width <= 0.0 {
            return Err(AppError::validation("layout width must be positive"));
        }
    }
    if let Some(height) = layout.height {
        if !height.is_finite() || height <= 0.0 {
            return Err(AppError::validation("layout height must be positive"));
        }
    }
    Ok(())
}

pub fn normalize_label(label: &str) -> Result<String, AppError> {
    let trimmed = label.trim();
    let len = char_len(trimmed);
    if !(1..=limits::NODE_LABEL_MAX).contains(&len) {
        return Err(AppError::validation("label must be 1 to 200 characters"));
    }
    Ok(trimmed.to_string())
}

fn has_hierarchy_cycle(children_by_parent: &HashMap<String, Vec<String>>) -> bool {
    let mut visiting = HashSet::new();
    let mut visited = HashSet::new();
    for id in children_by_parent.keys() {
        if walk(id, children_by_parent, &mut visiting, &mut visited) {
            return true;
        }
    }
    false
}

fn walk(
    id: &str,
    children_by_parent: &HashMap<String, Vec<String>>,
    visiting: &mut HashSet<String>,
    visited: &mut HashSet<String>,
) -> bool {
    if visiting.contains(id) {
        return true;
    }
    if visited.contains(id) {
        return false;
    }
    visiting.insert(id.to_string());
    if let Some(children) = children_by_parent.get(id) {
        for child in children {
            if walk(child, children_by_parent, visiting, visited) {
                return true;
            }
        }
    }
    visiting.remove(id);
    visited.insert(id.to_string());
    false
}
