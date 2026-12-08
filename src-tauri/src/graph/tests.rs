use serde_json::json;

use super::patch::GraphPatch;
use super::History;
use super::{apply_and_record, load_graph, redo, undo};
use crate::db::repo::projects;
use crate::db::Workspace;
use crate::error::AppErrorCode;

const NODE_A: &str = "11111111-1111-4111-8111-111111111111";
const NODE_B: &str = "22222222-2222-4222-8222-222222222222";
const NODE_C: &str = "55555555-5555-4555-8555-555555555555";
const EDGE_A: &str = "33333333-3333-4333-8333-333333333333";
const EDGE_B: &str = "66666666-6666-4666-8666-666666666666";
const WHEN: &str = "2026-01-01T00:00:00.000Z";

fn workspace() -> (Workspace, String) {
    let workspace = Workspace::open_in_memory().unwrap();
    let project = projects::create(workspace.connection(), "Atlas").unwrap();
    let id = project.id;
    (workspace, id)
}

fn node(project_id: &str, id: &str, label: &str) -> serde_json::Value {
    json!({
        "op": "create_node",
        "node": {
            "id": id,
            "projectId": project_id,
            "label": label,
            "kind": "concept",
            "origin": "user",
            "createdAt": WHEN,
            "updatedAt": WHEN
        }
    })
}

fn edge(
    project_id: &str,
    id: &str,
    source: &str,
    target: &str,
    relation: &str,
) -> serde_json::Value {
    json!({
        "op": "create_edge",
        "edge": {
            "id": id,
            "projectId": project_id,
            "sourceNodeId": source,
            "targetNodeId": target,
            "relation": relation,
            "origin": "user",
            "createdAt": WHEN,
            "updatedAt": WHEN
        }
    })
}

fn patch(project_id: &str, revision: i64, ops: serde_json::Value) -> GraphPatch {
    serde_json::from_value(json!({
        "projectId": project_id,
        "baseRevision": revision,
        "ops": ops
    }))
    .unwrap()
}

#[test]
fn patch_persists_in_one_revision() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    let graph = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            0,
            json!([
                node(&project_id, NODE_A, "  River  "),
                node(&project_id, NODE_B, "Sea"),
                edge(&project_id, EDGE_A, NODE_A, NODE_B, "parent_of")
            ]),
        ),
    )
    .unwrap();
    assert_eq!(graph.revision, 1);
    assert_eq!(graph.nodes[0].label, "River");
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(
        load_graph(workspace.connection(), &project_id)
            .unwrap()
            .revision,
        1
    );

    let stale = apply_and_record(
        &mut workspace,
        &mut history,
        patch(&project_id, 0, json!([node(&project_id, NODE_C, "Lake")])),
    )
    .unwrap_err();
    assert_eq!(stale.code, AppErrorCode::Conflict);
    assert_eq!(
        load_graph(workspace.connection(), &project_id)
            .unwrap()
            .nodes
            .len(),
        2
    );
}

#[test]
fn rejected_patch_leaves_the_graph_unchanged() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    let err = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            0,
            json!([
                node(&project_id, NODE_A, "River"),
                edge(&project_id, EDGE_A, NODE_A, NODE_A, "related_to")
            ]),
        ),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::Invariant);
    let graph = load_graph(workspace.connection(), &project_id).unwrap();
    assert!(graph.nodes.is_empty());
    assert_eq!(graph.revision, 0);
    assert!(history.pop_undo(&project_id).is_err());
}

#[test]
fn hierarchy_rules_match_the_schema() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            0,
            json!([
                node(&project_id, NODE_A, "A"),
                node(&project_id, NODE_B, "B"),
                node(&project_id, NODE_C, "C")
            ]),
        ),
    )
    .unwrap();

    let two_parents = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            1,
            json!([
                edge(&project_id, EDGE_A, NODE_A, NODE_C, "parent_of"),
                edge(&project_id, EDGE_B, NODE_B, NODE_C, "parent_of")
            ]),
        ),
    )
    .unwrap_err();
    assert_eq!(two_parents.code, AppErrorCode::Invariant);

    let cycle = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            1,
            json!([
                edge(&project_id, EDGE_A, NODE_A, NODE_B, "parent_of"),
                edge(&project_id, EDGE_B, NODE_B, NODE_A, "parent_of")
            ]),
        ),
    )
    .unwrap_err();
    assert_eq!(cycle.code, AppErrorCode::Invariant);

    let allowed = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            1,
            json!([
                edge(&project_id, EDGE_A, NODE_A, NODE_B, "related_to"),
                edge(&project_id, EDGE_B, NODE_B, NODE_A, "related_to")
            ]),
        ),
    )
    .unwrap();
    assert_eq!(allowed.edges.len(), 2);
}

#[test]
fn undo_and_redo_round_trip() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    apply_and_record(
        &mut workspace,
        &mut history,
        patch(&project_id, 0, json!([node(&project_id, NODE_A, "River")])),
    )
    .unwrap();
    let undone = undo(&mut workspace, &mut history, &project_id).unwrap();
    assert!(undone.nodes.is_empty());
    assert_eq!(undone.revision, 2);
    let redone = redo(&mut workspace, &mut history, &project_id).unwrap();
    assert_eq!(redone.nodes.len(), 1);
    assert_eq!(redone.nodes[0].label, "River");
    assert_eq!(redone.revision, 3);
}

#[test]
fn delete_node_removes_edges_and_layouts() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            0,
            json!([
                node(&project_id, NODE_A, "River"),
                node(&project_id, NODE_B, "Sea"),
                edge(&project_id, EDGE_A, NODE_A, NODE_B, "related_to"),
                {
                    "op": "set_layout",
                    "layout": {"nodeId": NODE_A, "viewMode": "knowledge_graph", "x": 10.0, "y": 20.0}
                }
            ]),
        ),
    )
    .unwrap();
    let graph = apply_and_record(
        &mut workspace,
        &mut history,
        patch(
            &project_id,
            1,
            json!([{ "op": "delete_node", "nodeId": NODE_A }]),
        ),
    )
    .unwrap();
    assert_eq!(graph.nodes.len(), 1);
    assert!(graph.edges.is_empty());
    assert!(graph.layouts.is_empty());
}

#[test]
fn strict_payloads_reject_react_flow_fields() {
    let (workspace, project_id) = workspace();
    let mut payload = node(&project_id, NODE_A, "River");
    payload["node"]["position"] = json!({"x": 1, "y": 2});
    let err = serde_json::from_value::<GraphPatch>(json!({
        "projectId": project_id,
        "baseRevision": 0,
        "ops": [payload]
    }))
    .unwrap_err();
    let _ = workspace;
    assert!(err.to_string().contains("position") || err.to_string().contains("unknown"));
}

#[test]
fn collision_is_a_conflict() {
    let (mut workspace, project_id) = workspace();
    let mut history = History::default();
    apply_and_record(
        &mut workspace,
        &mut history,
        patch(&project_id, 0, json!([node(&project_id, NODE_A, "River")])),
    )
    .unwrap();
    let err = apply_and_record(
        &mut workspace,
        &mut history,
        patch(&project_id, 1, json!([node(&project_id, NODE_A, "Other")])),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::Conflict);
}
