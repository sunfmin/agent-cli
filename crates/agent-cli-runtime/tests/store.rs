//! The store, below what the test tool reaches.

use agent_cli_runtime::{Refusal, db::Store};
use serde_json::json;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "agent-cli-runtime-store-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn export_writes_each_kind_of_value_as_json() {
    let db = scratch("kinds").join("kinds.db");
    let mut store = Store::open(
        "kinds",
        Some(&db),
        &["CREATE TABLE \"a\"\"b\" (n, r, t, b, z)"],
    )
    .unwrap();
    store
        .connection()
        .execute(
            "INSERT INTO \"a\"\"b\" VALUES (1, 1.5, 'x', x'00ff', NULL)",
            [],
        )
        .unwrap();
    let export = store.export().unwrap();
    assert_eq!(export["version"], 1);
    assert_eq!(
        export["tables"]["a\"b"],
        json!([{"n": 1, "r": 1.5, "t": "x", "b": "00ff", "z": null}])
    );
}

#[test]
fn a_step_that_fails_leaves_the_store_at_the_step_before() {
    let db = scratch("failing").join("failing.db");
    let steps = ["CREATE TABLE a (x)", "NOT SQL"];
    let refusal = Store::open("failing", Some(&db), &steps).err().unwrap();
    assert!(matches!(refusal, Refusal::Store { .. }), "{refusal:?}");
    let store = Store::open("failing", Some(&db), &steps[..1]).unwrap();
    assert_eq!(store.export().unwrap()["version"], 1);
}

#[test]
fn a_store_that_cannot_be_opened_is_refused() {
    let dir = scratch("directory");
    std::fs::create_dir_all(&dir).unwrap();
    let refusal = Store::open("directory", Some(&dir), &[]).err().unwrap();
    assert!(matches!(refusal, Refusal::Store { .. }), "{refusal:?}");
}

#[test]
fn with_no_db_the_store_is_in_the_data_directory() {
    let path = Store::path("agent-cli-runtime-no-such-tool", None).unwrap();
    assert!(
        path.ends_with("agent-cli-runtime-no-such-tool/agent-cli-runtime-no-such-tool.db"),
        "{path:?}"
    );
}
