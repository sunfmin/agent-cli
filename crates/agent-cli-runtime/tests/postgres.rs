//! The Postgres store, each test on a throwaway cluster of its own: initdb
//! into a temp dir, started on a unix socket there, stopped and removed when
//! the test ends. The Postgres it runs is the one `tests/postgres.sh` of the
//! repo names.

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use agent_cli_runtime::{Refusal, db, pg::Store};
use serde_json::json;

/// A throwaway Postgres cluster, stopped and removed on drop.
struct Cluster {
    dir: PathBuf,
    bin: PathBuf,
}

impl Cluster {
    fn start(name: &str) -> Cluster {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
        let found = Command::new("sh").arg(&script).output().unwrap();
        assert!(
            found.status.success(),
            "{}",
            String::from_utf8_lossy(&found.stderr)
        );
        let bin = PathBuf::from(String::from_utf8(found.stdout).unwrap().trim());
        // Short: a unix socket's path is at most 103 bytes on macOS.
        let dir = std::env::temp_dir().join(format!("acr-pg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("s")).unwrap();
        let cluster = Cluster { dir, bin };
        cluster.run(
            "initdb",
            &[
                "-A",
                "trust",
                "-U",
                "postgres",
                "--no-locale",
                "-E",
                "UTF8",
                "-D",
            ],
            &[&cluster.dir.join("data")],
        );
        let options = format!(
            "-k {} -c listen_addresses= -F",
            cluster.dir.join("s").display()
        );
        cluster.run(
            "pg_ctl",
            &["-w", "-o", &options, "start", "-D"],
            &[
                &cluster.dir.join("data"),
                Path::new("-l"),
                &cluster.dir.join("log"),
            ],
        );
        cluster
    }

    fn run(&self, program: &str, args: &[&str], paths: &[&Path]) {
        let output = Command::new(self.bin.join(program))
            .args(args)
            .args(paths)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{program}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// The connection string of database `name`, made empty first.
    fn database(&self, name: &str) -> String {
        let mut admin = postgres::Client::connect(&self.url("postgres"), postgres::NoTls).unwrap();
        admin
            .batch_execute(&format!("CREATE DATABASE \"{name}\""))
            .unwrap();
        self.url(name)
    }

    fn url(&self, database: &str) -> String {
        format!(
            "host={} user=postgres dbname={database}",
            self.dir.join("s").display()
        )
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        let _ = Command::new(self.bin.join("pg_ctl"))
            .args(["-w", "-m", "immediate", "stop", "-D"])
            .arg(self.dir.join("data"))
            .output();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open(url: &str, steps: &[&str]) -> Result<Store, Refusal> {
    Store::open("notes", Some(Path::new(url)), steps)
}

#[test]
fn the_first_open_makes_and_migrates_the_store_and_the_next_writes_nothing() {
    let cluster = Cluster::start("first");
    let url = cluster.database("notes");
    let steps = ["CREATE TABLE note (id bigint PRIMARY KEY, body text NOT NULL)"];
    let mut store = open(&url, &steps).unwrap();
    assert_eq!(
        store.export().unwrap(),
        json!({"version": 1, "tables": {"note": []}})
    );
    drop(store);
    let mut store = open(&url, &steps).unwrap();
    assert_eq!(store.export().unwrap()["version"], 1);
}

#[test]
fn a_store_newer_than_the_binary_is_refused() {
    let cluster = Cluster::start("newer");
    let url = cluster.database("notes");
    open(&url, &["CREATE TABLE a (x int)", "CREATE TABLE b (x int)"]).unwrap();
    let refusal = open(&url, &["CREATE TABLE a (x int)"]).err().unwrap();
    assert_eq!(refusal, Refusal::StoreNewer { store: 2, known: 1 });
    assert_eq!(refusal.code(), "store_newer");
}

#[test]
fn a_step_that_fails_leaves_the_store_at_the_step_before() {
    let cluster = Cluster::start("failing");
    let url = cluster.database("notes");
    let steps = ["CREATE TABLE a (x int)", "NOT SQL"];
    let refusal = open(&url, &steps).err().unwrap();
    assert!(matches!(refusal, Refusal::Store { .. }), "{refusal:?}");
    let mut store = open(&url, &steps[..1]).unwrap();
    assert_eq!(store.export().unwrap()["version"], 1);
}

#[test]
fn with_no_db_and_no_environment_the_store_is_refused() {
    let refusal = Store::open("agent-cli-runtime-no-such-tool", None, &[])
        .err()
        .unwrap();
    assert_eq!(refusal.code(), "no_store_url");
    let refusal = open("host=/nowhere-at-all dbname=x", &[]).err().unwrap();
    assert!(matches!(refusal, Refusal::Store { .. }), "{refusal:?}");
}

/// How many processes open a store not yet made at once.
const AT_ONCE: usize = 8;

#[test]
fn a_store_opened_from_many_processes_at_once_is_migrated_once() {
    let cluster = Cluster::start("processes");
    let url = cluster.database("notes");
    let children: Vec<Child> = (0..AT_ONCE).map(|_| child("open", &url)).collect();
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let mut store = open(&url, &CHILD_STEPS).unwrap();
    let export = store.export().unwrap();
    assert_eq!(export["version"], 2);
    assert_eq!(export["tables"]["ran"], json!([{"step": 2}]));
}

#[test]
fn a_write_killed_in_its_transaction_leaves_nothing_and_one_that_committed_all() {
    let cluster = Cluster::start("killed");
    let url = cluster.database("notes");
    let mut killed = child("write", &url);
    // Past the test harness's own lines, to the child's.
    let said = BufReader::new(killed.stdout.take().unwrap())
        .lines()
        .map(Result::unwrap)
        .find(|line| line == "half");
    assert!(said.is_some(), "the child ended before half its write");
    killed.kill().unwrap();
    killed.wait().unwrap();
    let mut store = open(&url, &CHILD_STEPS).unwrap();
    let count = |store: &mut Store| -> i64 {
        store
            .client()
            .query_one("SELECT count(*) FROM ran", &[])
            .unwrap()
            .get(0)
    };
    // The step's one row, and none of the killed write's.
    assert_eq!(count(&mut store), 1);
    let mut whole = child("write", &url);
    whole.stdin.take().unwrap().write_all(b"go\n").unwrap();
    assert!(whole.wait().unwrap().success());
    assert_eq!(count(&mut store), 1 + WRITTEN);
}

#[test]
fn a_dry_run_runs_the_write_s_transaction_and_leaves_no_row() {
    let cluster = Cluster::start("dry");
    let url = cluster.database("notes");
    let mut store = open(
        &url,
        &["CREATE TABLE note (id bigserial PRIMARY KEY, body text NOT NULL)"],
    )
    .unwrap();
    let mut transaction = store.client().transaction().unwrap();
    let id: i64 = transaction
        .query_one("INSERT INTO note (body) VALUES ('x') RETURNING id", &[])
        .unwrap()
        .get(0);
    assert_eq!(id, 1);
    transaction.rollback().unwrap();
    assert_eq!(store.export().unwrap()["tables"]["note"], json!([]));
}

#[test]
fn export_answers_as_the_sqlite_store_does_for_the_same_data() {
    let cluster = Cluster::start("export");
    let url = cluster.database("kinds");
    let mut store = open(
        &url,
        &["CREATE TABLE \"a\"\"b\" (n bigint, r double precision, t text, b bytea, z text)"],
    )
    .unwrap();
    store
        .client()
        .batch_execute("INSERT INTO \"a\"\"b\" VALUES (1, 1.5, 'x', '\\x00ff', NULL)")
        .unwrap();
    let sqlite_path = cluster.dir.join("kinds.db");
    let mut sqlite = db::Store::open(
        "kinds",
        Some(&sqlite_path),
        &["CREATE TABLE \"a\"\"b\" (n, r, t, b, z)"],
    )
    .unwrap();
    sqlite
        .connection()
        .execute(
            "INSERT INTO \"a\"\"b\" VALUES (1, 1.5, 'x', x'00ff', NULL)",
            [],
        )
        .unwrap();
    let export = store.export().unwrap();
    let sqlite = sqlite.export().unwrap();
    // The tests build `db` with `jobs`, whose tables only SQLite has here.
    assert_eq!(export["version"], sqlite["version"]);
    assert_eq!(export["tables"]["a\"b"], sqlite["tables"]["a\"b"]);
    assert_eq!(export["tables"].as_object().unwrap().len(), 1);
    assert_eq!(
        export["tables"]["a\"b"],
        json!([{"n": 1, "r": 1.5, "t": "x", "b": "00ff", "z": null}])
    );
}

#[test]
fn export_answers_other_kinds_of_value_as_postgres_writes_them() {
    let cluster = Cluster::start("others");
    let url = cluster.database("others");
    let mut store = open(
        &url,
        &["CREATE TABLE o (yes boolean, small smallint, f real, d date, v varchar(3))"],
    )
    .unwrap();
    store
        .client()
        .batch_execute("INSERT INTO o VALUES (true, 2, 0.5, '2026-12-04', 'abc')")
        .unwrap();
    assert_eq!(
        store.export().unwrap()["tables"]["o"],
        json!([{"yes": true, "small": 2, "f": 0.5, "d": "2026-12-04", "v": "abc"}])
    );
}

/// The steps of the store [`child`] opens.
const CHILD_STEPS: [&str; 2] = ["CREATE TABLE ran (step int)", "INSERT INTO ran VALUES (2)"];

/// How many rows a `write` child writes in its one transaction.
const WRITTEN: i64 = 100;

/// This test binary again, running [`as_child`] in `mode` on store `url`:
/// another process, as a tool's other servers are.
fn child(mode: &str, url: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "as_child", "--ignored", "--nocapture", "--quiet"])
        .env("ACR_PG_MODE", mode)
        .env("ACR_PG_URL", url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

/// What [`child`] runs: `open` opens the store; `write` writes [`WRITTEN`]
/// rows in one transaction, says `half` on stdout halfway and waits for a
/// line on stdin before the rest and the commit.
#[test]
#[ignore = "run by the tests above, as another process"]
fn as_child() {
    let (Ok(mode), Ok(url)) = (std::env::var("ACR_PG_MODE"), std::env::var("ACR_PG_URL")) else {
        return;
    };
    let mut store = open(&url, &CHILD_STEPS).unwrap();
    if mode != "write" {
        return;
    }
    let mut transaction = store.client().transaction().unwrap();
    for i in 0..WRITTEN {
        if i == WRITTEN / 2 {
            let mut stdout = std::io::stdout();
            writeln!(stdout, "half").unwrap();
            stdout.flush().unwrap();
            std::io::stdin().read_line(&mut String::new()).unwrap();
        }
        transaction
            .execute(
                "INSERT INTO ran VALUES ($1)",
                &[&(i32::try_from(i).unwrap())],
            )
            .unwrap();
    }
    transaction.commit().unwrap();
}
