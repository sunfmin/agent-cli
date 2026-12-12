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

/// A store already at its last step's version opens, and is read, while
/// another process holds the write lock: opening it takes no lock, so reads
/// never queue behind a store's writes.
#[test]
fn a_store_at_its_version_opens_while_another_writes() {
    let db = scratch("writing").join("writing.db");
    let steps = ["CREATE TABLE a (x)"];
    drop(Store::open("writing", Some(&db), &steps).unwrap());
    let mut writer = rusqlite::Connection::open(&db).unwrap();
    let writing = writer
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let start = std::time::Instant::now();
    let store = Store::open("writing", Some(&db), &steps).unwrap();
    assert_eq!(store.export().unwrap()["tables"]["a"], json!([]));
    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
    writing.rollback().unwrap();
}

/// How many open a store not yet made at once, in the tests below.
const AT_ONCE: usize = 16;

#[test]
fn a_store_not_yet_made_opened_from_many_threads_at_once_is_made_once() {
    let db = scratch("threads").join("threads.db");
    let steps = ["CREATE TABLE ran (step)", "INSERT INTO ran VALUES (2)"];
    let start = std::sync::Barrier::new(AT_ONCE);
    let opened: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..AT_ONCE)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    Store::open("threads", Some(&db), &steps).map(drop)
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for open in &opened {
        assert!(open.is_ok(), "{opened:?}");
    }
    let export = Store::open("threads", Some(&db), &steps)
        .unwrap()
        .export()
        .unwrap();
    assert_eq!(export["version"], 2);
    assert_eq!(export["tables"]["ran"], json!([{"step": 2}]));
}

#[test]
fn a_store_not_yet_made_opened_from_many_processes_at_once_is_made_once() {
    let db = scratch("processes").join("notes.db");
    let children: Vec<_> = (0..AT_ONCE)
        .map(|i| {
            std::process::Command::new(env!("CARGO_BIN_EXE_notes"))
                .args(["note", "add", &i.to_string(), "--db", db.to_str().unwrap()])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let answers: Vec<_> = children
        .into_iter()
        .map(|child| {
            let output = child.wait_with_output().unwrap();
            (
                output.status.code(),
                String::from_utf8(output.stdout).unwrap(),
            )
        })
        .collect();
    for (code, _) in &answers {
        assert_eq!(*code, Some(0), "{answers:?}");
    }
    let notes: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row("SELECT count(*) FROM note", [], |row| row.get(0))
        .unwrap();
    assert_eq!(notes, AT_ONCE as i64);
}
