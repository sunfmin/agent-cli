//! A store's changes, on each store: a write appends its changes in its own
//! transaction, a read answers its cursor, `changes` answers what came
//! after it, once, and on Postgres a reader never skips a change that
//! committed late.

mod cluster;

use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use agent_cli_runtime::{
    Outcome, Refused,
    changes::{Change, Changes, ChangesCommand, Edit, Log, Page},
    db, pg,
    stream::Events,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::json;

const STEPS: &[&str] = &["CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL)"];
const PG_STEPS: &[&str] = &["CREATE TABLE note (id bigint PRIMARY KEY, body text NOT NULL)"];

/// A thing of the test's: its owner's phone is personal.
#[derive(Serialize, JsonSchema)]
struct Note {
    id: i64,
    body: String,
    #[schemars(extend("x-personal" = "phone"))]
    phone: String,
}

fn note(id: i64, body: &str) -> Note {
    Note {
        id,
        body: body.to_owned(),
        phone: "+81 90 1234 5678".to_owned(),
    }
}

fn created(id: i64, body: &str) -> Edit {
    Edit::of("note", id, None, Some(&note(id, body))).unwrap()
}

/// What `changes` answers, or its refusal.
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(untagged)]
enum Answer {
    Page(Page),
    Refused(Refused),
}

impl From<Page> for Answer {
    fn from(page: Page) -> Answer {
        Answer::Page(page)
    }
}

impl From<Refused> for Answer {
    fn from(refused: Refused) -> Answer {
        Answer::Refused(refused)
    }
}

fn since(cursor: &str) -> ChangesCommand {
    ChangesCommand {
        since: Some(cursor.to_owned()),
        ..ChangesCommand::default()
    }
}

fn page(changes: &Changes, command: ChangesCommand) -> Page {
    match changes.answer(command, &mut Events::to(&mut io::sink())) {
        Answer::Page(page) => page,
        Answer::Refused(refused) => panic!("{refused:?}"),
    }
}

fn refused(changes: &Changes, command: ChangesCommand) -> String {
    match changes.answer(command, &mut Events::to(&mut io::sink())) {
        Answer::Refused(refused) => refused.faults[0].code.clone(),
        Answer::Page(page) => panic!("{page:?}"),
    }
}

fn ids(page: &Page) -> Vec<&str> {
    page.changes
        .iter()
        .map(|change| change.id.as_str())
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "agent-cli-runtime-changes-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("notes.db")
}

#[test]
fn a_page_of_changes_exits_0_and_answers_http_200_empty_or_not() {
    let change = Change {
        cursor: "1".into(),
        at: 0,
        kind: "note".into(),
        id: "1".into(),
        from: None,
        to: Some(json!({"id": 1})),
    };
    for changes in [vec![], vec![change]] {
        let page = Page {
            changes,
            cursor: "1".into(),
        };
        assert_eq!(page.exit_code(), 0, "{page:?}");
        assert_eq!(page.http_status(), 200, "{page:?}");
    }
}

#[test]
fn on_sqlite_a_write_appends_its_change_in_its_transaction_and_a_rolled_back_one_none() {
    let db = scratch("sqlite");
    let mut store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    let changes = Changes::new("notes", Some(&db), STEPS).unwrap();
    let read = store.connection().cursor().unwrap();
    assert_eq!(read, "0");

    let mut transaction = store.connection().transaction().unwrap();
    transaction
        .execute("INSERT INTO note VALUES (1, 'one')", [])
        .unwrap();
    transaction.append(&[created(1, "one")]).unwrap();
    // Not seen until its write commits: a reader of its own, which WAL
    // lets read beside the write.
    let reader = rusqlite::Connection::open(&db).unwrap();
    let count = |reader: &rusqlite::Connection| -> i64 {
        reader
            .query_row("SELECT count(*) FROM changes", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(count(&reader), 0);
    transaction.commit().unwrap();
    assert_eq!(count(&reader), 1);

    let mut rolled_back = store.connection().transaction().unwrap();
    rolled_back
        .execute("INSERT INTO note VALUES (2, 'two')", [])
        .unwrap();
    rolled_back.append(&[created(2, "two")]).unwrap();
    drop(rolled_back);

    let first = page(&changes, since(&read));
    assert_eq!(ids(&first), ["1"]);
    let Change {
        kind, from, to, at, ..
    } = &first.changes[0];
    assert_eq!(kind, "note");
    assert_eq!(*from, None);
    assert_eq!(
        *to,
        Some(json!({"id": 1, "body": "one", "phone": "+** ** **** 5678"}))
    );
    assert!(*at > 0);
    assert_eq!(first.cursor, store.connection().cursor().unwrap());
    assert_eq!(page(&changes, since(&first.cursor)).changes, []);
}

#[test]
fn on_postgres_a_write_appends_its_change_in_its_transaction_and_a_rolled_back_one_none() {
    let cluster = cluster::start("changes");
    let url = cluster.url();
    let at = Some(Path::new(&url));
    let mut store = pg::Store::open("notes", at, PG_STEPS).unwrap();
    let changes = Changes::postgres("notes", at, PG_STEPS).unwrap();
    let read = store.client().cursor().unwrap();

    let mut transaction = store.client().transaction().unwrap();
    transaction
        .execute("INSERT INTO note VALUES (1, 'one')", &[])
        .unwrap();
    transaction.append(&[created(1, "one")]).unwrap();
    assert_eq!(page(&changes, since(&read)).changes, []);
    transaction.commit().unwrap();

    let mut rolled_back = store.client().transaction().unwrap();
    rolled_back.append(&[created(2, "two")]).unwrap();
    rolled_back.rollback().unwrap();

    let first = page(&changes, since(&read));
    assert_eq!(ids(&first), ["1"]);
    assert_eq!(
        first.changes[0].to,
        Some(json!({"id": 1, "body": "one", "phone": "+** ** **** 5678"}))
    );
    assert_eq!(page(&changes, since(&first.cursor)).changes, []);
}

#[test]
fn on_postgres_a_reader_from_before_two_writes_in_flight_sees_both_once() {
    let cluster = cluster::start("inflight");
    let url = cluster.url();
    let at = Some(Path::new(&url));
    let mut store = pg::Store::open("notes", at, PG_STEPS).unwrap();
    let changes = Changes::postgres("notes", at, PG_STEPS).unwrap();
    let read = store.client().cursor().unwrap();

    // The first write takes the lower seq and holds it uncommitted.
    let mut first = store.client().transaction().unwrap();
    first.append(&[created(1, "first")]).unwrap();

    // The second, begun after it, tries to append and commit first.
    let (committed, done) = mpsc::channel();
    let url2 = url.clone();
    let second = thread::spawn(move || {
        let mut store = pg::Store::open("notes", Some(Path::new(&url2)), PG_STEPS).unwrap();
        let mut second = store.client().transaction().unwrap();
        second.append(&[created(2, "second")]).unwrap();
        second.commit().unwrap();
        committed.send(()).unwrap();
    });
    // It cannot: its append waits for the first's lock. Had it taken the
    // next seq and committed, a reader now would read it and its cursor
    // would pass over the first's seq for good.
    assert!(done.recv_timeout(Duration::from_millis(300)).is_err());
    let now = page(&changes, since(&read));
    assert_eq!(now.changes, []);

    first.commit().unwrap();
    done.recv_timeout(Duration::from_secs(10)).unwrap();
    second.join().unwrap();

    let mut seen = Vec::new();
    let mut cursor = now.cursor;
    for _ in 0..3 {
        let next = page(&changes, since(&cursor));
        seen.extend(next.changes.iter().map(|change| change.id.clone()));
        cursor = next.cursor;
    }
    assert_eq!(seen, ["1", "2"]);
    let whole = page(&changes, since(&read));
    assert_eq!(ids(&whole), ["1", "2"]);
}

#[test]
fn a_cursor_older_than_what_is_kept_is_refused_and_a_kind_filters() {
    let db = scratch("expired");
    let mut store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    let changes = Changes::new("notes", Some(&db), STEPS).unwrap();
    let connection = store.connection();
    connection.append(&[created(1, "old")]).unwrap();
    // Written eight days ago, past the 7 the store keeps by default.
    connection
        .execute("UPDATE changes SET at = at - 8 * 86400000", [])
        .unwrap();
    let edit = Edit::of::<Note>("other", 9, Some(&note(9, "x")), None).unwrap();
    connection.append(&[created(2, "new"), edit]).unwrap();

    assert_eq!(refused(&changes, since("0")), "cursor_expired");
    assert_eq!(refused(&changes, since("soon")), "bad_cursor");
    let kept = page(&changes, ChangesCommand::default());
    assert_eq!(ids(&kept), ["2", "9"]);
    assert_eq!(kept.changes[1].to, None);
    assert_eq!(page(&changes, since("1")).changes.len(), 2);
    let notes = page(
        &changes,
        ChangesCommand {
            kind: Some("note".to_owned()),
            ..since("1")
        },
    );
    assert_eq!(ids(&notes), ["2"]);
    // Past the change the filter left out too.
    assert_eq!(notes.cursor, kept.cursor);
    let one = page(
        &changes,
        ChangesCommand {
            limit: Some(1),
            ..since("1")
        },
    );
    assert_eq!((ids(&one), one.cursor.as_str()), (vec!["2"], "2"));

    // A retention of one day, kept in the store, prunes at the next write.
    connection.retain(1).unwrap();
    connection
        .execute("UPDATE changes SET at = at - 2 * 86400000", [])
        .unwrap();
    connection.append(&[created(3, "newer")]).unwrap();
    assert_eq!(refused(&changes, since("2")), "cursor_expired");
    assert_eq!(ids(&page(&changes, since("3"))), ["3"]);
    // A cursor at the last pruned is not expired: nothing after it was.
    assert_eq!(ids(&page(&changes, since(&kept.cursor))), ["3"]);
}

#[test]
fn follow_emits_each_change_as_it_commits_and_stops_after_its_limit() {
    let db = scratch("follow");
    let changes = Changes::new("notes", Some(&db), STEPS).unwrap();
    let mut store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    let read = store.connection().cursor().unwrap();
    let following = thread::spawn(move || {
        let mut out = Vec::new();
        let command = ChangesCommand {
            follow: true,
            limit: Some(2),
            ..since(&read)
        };
        let answer: Answer = changes.answer(command, &mut Events::to(&mut out));
        (String::from_utf8(out).unwrap(), answer)
    });
    thread::sleep(Duration::from_millis(100));
    store.connection().append(&[created(1, "one")]).unwrap();
    store.connection().append(&[created(2, "two")]).unwrap();
    let (out, answer) = following.join().unwrap();
    let events: Vec<serde_json::Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events.len(), 2, "{out}");
    assert_eq!(events[0]["event"]["id"], "1");
    assert_eq!(events[1]["event"]["id"], "2");
    assert_eq!(
        answer,
        Answer::Page(Page {
            changes: vec![],
            cursor: "2".to_owned()
        })
    );
}

#[test]
fn every_store_migrates_the_table_of_changes() {
    let db = scratch("export");
    let store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    let export = store.export().unwrap();
    assert_eq!(export["tables"]["changes"], json!([]));
    assert_eq!(export["cursor"], "0");
}

/// The runtime's tables this build's store holds: its features `jobs`,
/// `session`, `operators` and `support` included, as the tests build them.
const RUNTIME_TABLES: &[&str] = &[
    "changes",
    "job",
    "job_event",
    "job_step",
    "operator_audit",
    "operator_credential",
    "operator_plan",
    "runtime_config",
    "session_refresh",
    "session_revoked",
    "support_attachment",
    "support_message",
    "support_ticket",
];

#[test]
fn on_sqlite_a_wipe_of_the_tool_s_tables_and_changes_leaves_a_store_that_opens_again() {
    let db = scratch("wipe");
    let mut store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    assert_eq!(store.tables().unwrap(), ["note"]);
    assert_eq!(store.runtime_tables().unwrap(), RUNTIME_TABLES);
    let mut transaction = store.connection().transaction().unwrap();
    transaction
        .execute("INSERT INTO note VALUES (1, 'one')", [])
        .unwrap();
    transaction.append(&[created(1, "one")]).unwrap();
    transaction.commit().unwrap();

    // A wipe by the store's schema, every table of it, is refused at
    // `runtime_config` and leaves the store whole.
    let every: Vec<String> = store
        .tables()
        .unwrap()
        .into_iter()
        .chain(store.runtime_tables().unwrap())
        .collect();
    let transaction = store.connection().transaction().unwrap();
    let refused = every
        .iter()
        .find_map(|table| {
            transaction
                .execute(&format!("DELETE FROM {table}"), [])
                .err()
        })
        .unwrap();
    assert!(
        refused
            .to_string()
            .contains("runtime_config is the runtime's: a tool never deletes its rows"),
        "{refused}"
    );
    drop(transaction);

    // The wipe help database says: the tables the store answers a wipe
    // empties, the tool's and `changes`, never another of the runtime's.
    let tables = store.wiped_tables().unwrap();
    assert_eq!(tables, ["changes", "note"]);
    let transaction = store.connection().transaction().unwrap();
    for table in &tables {
        transaction
            .execute(&format!("DELETE FROM {table}"), [])
            .unwrap();
    }
    transaction.commit().unwrap();
    drop(store);

    let mut store = db::Store::open("notes", Some(&db), STEPS).unwrap();
    let export = store.export().unwrap();
    assert_eq!(export["tables"]["note"], json!([]));
    assert_eq!(export["tables"]["changes"], json!([]));
    let cursor = export["cursor"].as_str().unwrap().to_owned();
    let mut transaction = store.connection().transaction().unwrap();
    transaction.append(&[created(2, "two")]).unwrap();
    transaction.commit().unwrap();
    let changes = Changes::new("notes", Some(&db), STEPS).unwrap();
    assert_eq!(ids(&page(&changes, since(&cursor))), ["2"]);
}

#[test]
fn on_postgres_a_wipe_of_the_tool_s_tables_and_changes_leaves_a_store_that_opens_again() {
    let cluster = cluster::start("wipe");
    let url = cluster.url();
    let at = Some(Path::new(&url));
    let mut store = pg::Store::open("notes", at, PG_STEPS).unwrap();
    assert_eq!(store.tables().unwrap(), ["note"]);
    let mut runtime = RUNTIME_TABLES.to_vec();
    runtime.push("store_version");
    runtime.sort_unstable();
    assert_eq!(store.runtime_tables().unwrap(), runtime);
    let mut transaction = store.client().transaction().unwrap();
    transaction
        .execute("INSERT INTO note VALUES (1, 'one')", &[])
        .unwrap();
    transaction.append(&[created(1, "one")]).unwrap();
    transaction.commit().unwrap();

    // A wipe by the store's schema is refused at the tables of the
    // runtime's versions, deleted or truncated, and leaves the store whole.
    for kept in ["runtime_config", "store_version"] {
        for wipe in [format!("DELETE FROM {kept}"), format!("TRUNCATE {kept}")] {
            let refused = store.client().batch_execute(&wipe).unwrap_err();
            let refused = refused.as_db_error().unwrap().message().to_owned();
            assert_eq!(
                refused,
                format!(
                    "{kept} is the runtime's: a tool never deletes its rows (agent-cli help database)"
                ),
                "{wipe}"
            );
        }
    }

    // The wipe help database says: the tables the store answers a wipe
    // empties, the tool's and `changes`, never another of the runtime's.
    let tables = store.wiped_tables().unwrap();
    assert_eq!(tables, ["changes", "note"]);
    let mut transaction = store.client().transaction().unwrap();
    for table in &tables {
        transaction
            .batch_execute(&format!("DELETE FROM {table}"))
            .unwrap();
    }
    transaction.commit().unwrap();
    drop(store);

    let mut store = pg::Store::open("notes", at, PG_STEPS).unwrap();
    let export = store.export().unwrap();
    assert_eq!(export["tables"]["note"], json!([]));
    assert_eq!(export["tables"]["changes"], json!([]));
    let cursor = export["cursor"].as_str().unwrap().to_owned();
    let mut transaction = store.client().transaction().unwrap();
    transaction.append(&[created(2, "two")]).unwrap();
    transaction.commit().unwrap();
    let changes = Changes::postgres("notes", at, PG_STEPS).unwrap();
    assert_eq!(ids(&page(&changes, since(&cursor))), ["2"]);
}
