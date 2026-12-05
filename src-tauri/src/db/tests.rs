use rusqlite::params;

use super::repo::{projects, runs, settings, sources};
use super::time::parse_timestamp;
use super::Workspace;
use crate::error::AppErrorCode;

#[test]
fn migration_records_version_once() {
    let mut workspace = Workspace::open_in_memory().expect("memory db");
    super::migrate::migrate(workspace.connection_mut()).expect("second migrate");
    let count: i64 = workspace
        .connection()
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    let applied_at: String = workspace
        .connection()
        .query_row(
            "SELECT applied_at FROM schema_migrations WHERE version = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    parse_timestamp(&applied_at).unwrap();
    let info = super::repo::workspace::info(workspace.connection()).unwrap();
    assert_eq!(info.schema_version, 1);
    assert_eq!(info.project_count, 0);
}

#[test]
fn reopening_a_file_does_not_apply_the_migration_again() {
    let dir = std::env::temp_dir().join(format!("weivgraph-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("weivgraph.sqlite");
    Workspace::open(&path).unwrap();
    let workspace = Workspace::open(&path).unwrap();
    let count: i64 = workspace
        .connection()
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);
    drop(workspace);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn foreign_keys_reject_an_edge_without_nodes() {
    let workspace = Workspace::open_in_memory().unwrap();
    let project = projects::create(workspace.connection(), "Notes").unwrap();
    let err = workspace
        .connection()
        .execute(
            "INSERT INTO relation_edges (
                id, project_id, source_node_id, target_node_id, relation, origin, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 'related_to', 'user', ?5, ?5)",
            params![
                "33333333-3333-4333-8333-333333333333",
                project.id,
                "11111111-1111-4111-8111-111111111111",
                "22222222-2222-4222-8222-222222222222",
                "2026-01-01T00:00:00.000Z"
            ],
        )
        .unwrap_err();
    let mapped = super::map_db(err);
    assert_eq!(mapped.code, AppErrorCode::Invariant);
}

#[test]
fn project_commands_round_trip_and_cascade() {
    let workspace = Workspace::open_in_memory().unwrap();
    let err = projects::create(workspace.connection(), "   ").unwrap_err();
    assert_eq!(err.code, AppErrorCode::Validation);

    let project = projects::create(workspace.connection(), "  Atlas  ").unwrap();
    assert_eq!(project.name, "Atlas");
    assert_eq!(project.default_view, "knowledge_graph");
    assert_eq!(project.revision, 0);
    assert_eq!(project.schema_version, 1);
    parse_timestamp(&project.created_at).unwrap();

    let renamed = projects::rename(workspace.connection(), &project.id, "Maps").unwrap();
    assert_eq!(renamed.name, "Maps");
    assert_eq!(renamed.revision, 0);

    let viewed =
        settings::set_default_view(workspace.connection(), &project.id, "mind_map").unwrap();
    assert_eq!(viewed.default_view, "mind_map");
    assert_eq!(
        settings::get_default_view(workspace.connection(), &project.id).unwrap(),
        "mind_map"
    );
    assert!(settings::set_default_view(workspace.connection(), &project.id, "grid").is_err());

    let listed = projects::list(workspace.connection()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Maps");
    assert_eq!(listed[0].node_count, 0);

    projects::delete(workspace.connection(), &project.id).unwrap();
    assert!(projects::get(workspace.connection(), &project.id).is_err());
    assert!(projects::list(workspace.connection()).unwrap().is_empty());
}

#[test]
fn deleting_a_project_removes_its_sources() {
    let mut workspace = Workspace::open_in_memory().unwrap();
    let project = projects::create(workspace.connection(), "Notes").unwrap();
    let created = sources::create_note(
        workspace.connection_mut(),
        &project.id,
        "  Field note  ",
        "Water moves downhill.",
    )
    .unwrap();
    assert_eq!(created.source.title, "Field note");
    assert_eq!(created.source.kind, "note");
    assert_eq!(created.source.extract_status, "ready");
    assert!(created.error.is_none());
    let extract = created.extract.expect("note extract");
    assert_eq!(extract.text, "Water moves downhill.");
    assert_eq!(extract.blocks.len(), 1);
    assert_eq!(extract.blocks[0].kind, "paragraph");

    let listed = sources::list_for_project(workspace.connection(), &project.id).unwrap();
    assert_eq!(listed.len(), 1);
    projects::delete(workspace.connection(), &project.id).unwrap();
    let remaining: i64 = workspace
        .connection()
        .query_row("SELECT COUNT(*) FROM sources", [], |row| row.get(0))
        .unwrap();
    let extracts: i64 = workspace
        .connection()
        .query_row("SELECT COUNT(*) FROM extracted_contents", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(remaining, 0);
    assert_eq!(extracts, 0);
}

#[test]
fn generation_history_rejects_credentials() {
    let workspace = Workspace::open_in_memory().unwrap();
    let project = projects::create(workspace.connection(), "Notes").unwrap();
    let id = "44444444-4444-4444-8444-444444444444";
    let bad = runs::fresh(
        &project.id,
        id,
        r#"{"projectId":"x","apiKey":"should-not-be-stored"}"#,
    );
    let err = runs::insert(workspace.connection(), &bad).unwrap_err();
    assert_eq!(err.code, AppErrorCode::Validation);

    let mut run = runs::fresh(
        &project.id,
        id,
        r#"{"projectId":"11111111-1111-4111-8111-111111111111","sourceIds":[],"focus":null,"includeExistingGraph":false}"#,
    );
    run.request_json = format!(
        r#"{{"projectId":"{}","sourceIds":["{id}"],"focus":null,"includeExistingGraph":true}}"#,
        project.id
    );
    runs::insert(workspace.connection(), &run).unwrap();
    let updated = runs::set_status(workspace.connection(), id, "discarded").unwrap();
    assert_eq!(updated.status, "discarded");
    assert_eq!(
        runs::list_for_project(workspace.connection(), &project.id)
            .unwrap()
            .len(),
        1
    );
}
