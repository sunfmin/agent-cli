//! The Postgres store, each test on a throwaway cluster of its own: a copy
//! of a cached initdb in a temp dir, started on a unix socket there, stopped
//! and removed when the test ends. The Postgres it runs is the one
//! `tests/postgres.sh` of the repo names.

mod cluster;

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
};

use agent_cli_runtime::{Refusal, db, pg::Store};
use serde_json::json;

fn open(url: &str, steps: &[&str]) -> Result<Store, Refusal> {
    Store::open("notes", Some(Path::new(url)), steps)
}

#[test]
fn the_first_open_makes_and_migrates_the_store_and_the_next_writes_nothing() {
    let cluster = cluster::start("first");
    let url = cluster.url();
    let steps = ["CREATE TABLE note (id bigint PRIMARY KEY, body text NOT NULL)"];
    let mut store = open(&url, &steps).unwrap();
    // The tests build `jobs`, `session`, `operators` and `support`: their tables are
    // migrated after the tool's.
    assert_eq!(
        store.export().unwrap(),
        json!({"version": 1, "cursor": "0", "tables": {
            "changes": [],
            "job": [],
            "job_event": [],
            "job_step": [],
            "note": [],
            "operator_audit": [],
            "operator_credential": [],
            "operator_plan": [],
            "runtime_config": [
                {"key": "runtime_config.version", "value": "1"},
                {"key": "changes.version", "value": "1"},
                {"key": "jobs.version", "value": "1"},
                {"key": "session.version", "value": "1"},
                {"key": "operators.version", "value": "2"},
                {"key": "support.version", "value": "1"},
            ],
            "session_refresh": [],
            "session_revoked": [],
            "support_attachment": [],
            "support_message": [],
            "support_ticket": [],
        }})
    );
    drop(store);
    let mut store = open(&url, &steps).unwrap();
    assert_eq!(store.export().unwrap()["version"], 1);
}

#[test]
fn a_store_newer_than_the_binary_is_refused() {
    let cluster = cluster::start("newer");
    let url = cluster.url();
    open(&url, &["CREATE TABLE a (x int)", "CREATE TABLE b (x int)"]).unwrap();
    let refusal = open(&url, &["CREATE TABLE a (x int)"]).err().unwrap();
    assert_eq!(refusal, Refusal::StoreNewer { store: 2, known: 1 });
    assert_eq!(refusal.code(), "store_newer");
}

#[test]
fn a_step_that_fails_leaves_the_store_at_the_step_before() {
    let cluster = cluster::start("failing");
    let url = cluster.url();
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
    let cluster = cluster::start("processes");
    let url = cluster.url();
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
    let cluster = cluster::start("killed");
    let url = cluster.url();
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
fn export_answers_as_the_sqlite_store_does_for_the_same_data() {
    let cluster = cluster::start("export");
    let url = cluster.url();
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
    // The tests build `jobs`, whose tables both have, each its own steps.
    assert_eq!(export["version"], sqlite["version"]);
    let names = |export: &serde_json::Value| -> Vec<String> {
        export["tables"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    assert_eq!(names(&export), names(&sqlite));
    for table in names(&export)
        .iter()
        .filter(|name| *name != "runtime_config")
    {
        assert_eq!(export["tables"][table], sqlite["tables"][table], "{table}");
    }
    assert_eq!(
        export["tables"]["a\"b"],
        json!([{"n": 1, "r": 1.5, "t": "x", "b": "00ff", "z": null}])
    );
}

/// Other kinds of value are exported as Postgres writes them; and a dry
/// run's write, its transaction run and rolled back, leaves no row.
#[test]
fn export_answers_other_kinds_of_value_and_no_row_of_a_dry_run() {
    let cluster = cluster::start("others");
    let url = cluster.url();
    let mut store = open(
        &url,
        &[
            "CREATE TABLE o (yes boolean, small smallint, f real, d date, v varchar(3))",
            "CREATE TABLE note (id bigserial PRIMARY KEY, body text NOT NULL)",
        ],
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
    store
        .client()
        .batch_execute("INSERT INTO o VALUES (true, 2, 0.5, '2026-12-04', 'abc')")
        .unwrap();
    assert_eq!(
        store.export().unwrap()["tables"]["o"],
        json!([{"yes": true, "small": 2, "f": 0.5, "d": "2026-12-04", "v": "abc"}])
    );
}

/// What a caller names a cluster decides neither whether it starts nor what
/// it shares: two of one process, of one name longer than a socket's path
/// leaves room for, both answer, each from a directory of its own that holds
/// the name.
#[test]
fn two_clusters_of_one_long_name_both_answer_each_from_its_own_directory() {
    let name = "n".repeat(60);
    let clusters = [cluster::start(&name), cluster::start(&name)];
    assert_ne!(clusters[0].dir, clusters[1].dir);
    for cluster in &clusters {
        let data: String = postgres::Client::connect(&cluster.url(), postgres::NoTls)
            .and_then(|mut client| client.query_one("SHOW data_directory", &[]))
            .unwrap()
            .get(0);
        assert_eq!(Path::new(&data), cluster.dir.join("data"));
        assert_eq!(
            std::fs::read_to_string(cluster.dir.join("name")).unwrap(),
            name
        );
    }
}

/// Where the temp dir alone leaves a socket's path no room, the start fails
/// before any Postgres runs, naming the path, its length and the limit.
#[test]
fn a_temp_dir_too_long_for_a_socket_is_refused_before_postgres_runs() {
    let base = std::env::temp_dir().join(format!("acr-long-{}", std::process::id()));
    let temp = base.join("t".repeat(120));
    std::fs::create_dir_all(&temp).unwrap();
    let child = as_child_in("start", "")
        .env("TMPDIR", &temp)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let dir = temp.join(format!("acr-pg-{}-0", child.id()));
    let output = child.wait_with_output().unwrap();
    let data = dir.join("data").exists();
    let _ = std::fs::remove_dir_all(&base);
    assert!(!output.status.success(), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    let socket = dir.join("s/.s.PGSQL.5432").display().to_string();
    let limit = if cfg!(target_os = "linux") { 107 } else { 103 };
    let refused = format!("{socket} is {} bytes, over the {limit}", socket.len());
    assert!(said.contains(&refused), "no `{refused}` in: {said}");
    assert!(!data, "initdb ran");
}

/// The steps of the store [`child`] opens.
const CHILD_STEPS: [&str; 2] = ["CREATE TABLE ran (step int)", "INSERT INTO ran VALUES (2)"];

/// How many rows a `write` child writes in its one transaction.
const WRITTEN: i64 = 100;

/// This test binary again, running [`as_child`] in `mode` on store `url`:
/// another process, as a tool's other servers are.
fn child(mode: &str, url: &str) -> Child {
    as_child_in(mode, url).spawn().unwrap()
}

/// The command [`child`] spawns, for one with an environment of its own.
fn as_child_in(mode: &str, url: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "as_child", "--ignored", "--nocapture", "--quiet"])
        .env("ACR_PG_MODE", mode)
        .env("ACR_PG_URL", url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    command
}

/// What [`child`] runs: `start` starts a cluster, on no store; `open` opens
/// the store; `write` writes [`WRITTEN`]
/// rows in one transaction, says `half` on stdout halfway and waits for a
/// line on stdin before the rest and the commit.
#[test]
#[ignore = "run by the tests above, as another process"]
fn as_child() {
    let (Ok(mode), Ok(url)) = (std::env::var("ACR_PG_MODE"), std::env::var("ACR_PG_URL")) else {
        return;
    };
    if mode == "start" {
        cluster::start("child");
        return;
    }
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

/// A cluster whose test process was killed, so never dropped, is stopped
/// and removed by the next one started: killed runs never use up the
/// host's shared memory.
#[test]
fn a_cluster_left_by_a_dead_process_is_stopped_by_the_next_start() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
    // Its owner lives while it starts, so no other test's start reaps it.
    let mut owner = Command::new("sleep").arg("60").spawn().unwrap();
    let left = std::env::temp_dir().join(format!("acr-pg-{}-left", owner.id()));
    let _ = std::fs::remove_dir_all(&left);
    let started = Command::new("sh")
        .arg(&script)
        .arg("start")
        .arg(&left)
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    assert!(left.join("data/postmaster.pid").exists());
    owner.kill().unwrap();
    owner.wait().unwrap();
    let _next = cluster::start("next");
    assert!(!left.exists(), "{} is still there", left.display());
}

/// A cluster whose postmaster was killed outright leaves its System V
/// shared-memory segment, one of the 32 a macOS host allows: the next start
/// removes it, and leaves a live cluster's.
#[test]
fn a_killed_postmasters_segment_is_removed_by_the_next_start() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
    let live = cluster::start("live");
    // Its owner lives, so no other test's start stops it before it is killed.
    let mut owner = Command::new("sleep").arg("60").spawn().unwrap();
    let left = std::env::temp_dir().join(format!("acr-pg-{}-shm", owner.id()));
    let _ = std::fs::remove_dir_all(&left);
    let started = Command::new("sh")
        .arg(&script)
        .arg("start")
        .arg(&left)
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    let (pid, leaked) = postmaster(&left);
    // Its creator lives, so no start can remove it yet. Once killed, any
    // start on the host (another test's, another worker's) may remove it
    // before this one's: only what the next start leaves is asserted.
    assert!(segments().contains_key(&leaked), "no segment {leaked}");
    let killed = Command::new("kill").args(["-KILL", &pid]).status().unwrap();
    assert!(killed.success());
    // Its children leave when they see it gone; till then they hold it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while segments()
        .get(&leaked)
        .is_some_and(|attached| *attached != 0)
    {
        assert!(std::time::Instant::now() < deadline, "{leaked} still held");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _next = cluster::start("after");
    let after = segments();
    owner.kill().unwrap();
    owner.wait().unwrap();
    let _ = std::fs::remove_dir_all(&left);
    assert!(!after.contains_key(&leaked), "{leaked} is still there");
    let (_, kept) = postmaster(&live.dir);
    assert!(
        after.contains_key(&kept),
        "the live cluster's {kept} is gone"
    );
}

/// The pid of the postmaster of the cluster in `dir`, and the id of its
/// shared-memory segment, from its `postmaster.pid`.
fn postmaster(dir: &Path) -> (String, String) {
    let pid = std::fs::read_to_string(dir.join("data/postmaster.pid")).unwrap();
    let lines: Vec<&str> = pid.lines().collect();
    let segment = lines[6].split_whitespace().nth(1).unwrap().to_owned();
    (lines[0].to_owned(), segment)
}

/// Each System V shared-memory segment `ipcs -mo` lists, by id, with how
/// many processes are attached to it.
fn segments() -> std::collections::HashMap<String, u32> {
    let listed = Command::new("ipcs").arg("-mo").output().unwrap();
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| {
            let columns: Vec<&str> = line.split_whitespace().collect();
            (columns.first() == Some(&"m"))
                .then(|| (columns[1].to_owned(), columns[6].parse().unwrap()))
        })
        .collect()
}

/// A cluster starts from a copy of a template data directory, initdb'd once
/// per host and Postgres version into the user's cache: a second start
/// copies what the first one left there instead of running initdb. macOS
/// clones it in one call, which runs no `cp`; where that is refused, `cp`
/// copies it. Either way the cluster takes a write.
#[test]
fn a_cluster_starts_from_a_copy_of_the_cached_template() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
    let base = std::env::temp_dir().join(format!("acr-pg-{}-tpl", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let cache = base.join("cache");
    // Starts one on a host whose `refused`, a program, always fails.
    let start = |name: &str, refused: &str| {
        let bin = base.join(format!("no-{refused}"));
        std::fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink("/usr/bin/false", bin.join(refused)).unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        Command::new("sh")
            .arg(&script)
            .arg("start")
            .arg(base.join(name))
            .env("XDG_CACHE_HOME", &cache)
            .env("PATH", path)
            .output()
            .unwrap()
    };
    let stop = |name: &str| {
        let stopped = Command::new("sh")
            .arg(&script)
            .arg("stop")
            .arg(base.join(name))
            .status()
            .unwrap();
        assert!(stopped.success());
    };
    let made = start("a", "none");
    stop("a");
    assert!(made.status.success(), "{made:?}");
    let templates = data_dirs(&cache);
    assert_eq!(templates.len(), 1, "{templates:?}");
    std::fs::write(templates[0].join("planted"), "").unwrap();
    let mut ways = vec![("copied", "perl")];
    if cfg!(target_os = "macos") {
        ways.push(("cloned", "cp"));
    }
    for (name, refused) in ways {
        let started = start(name, refused);
        let planted = base.join(name).join("data/planted").exists();
        let url = String::from_utf8_lossy(&started.stdout).trim().to_owned();
        let written = postgres::Client::connect(&url, postgres::NoTls).and_then(|mut client| {
            client.batch_execute("CREATE TABLE note (id int); INSERT INTO note VALUES (7)")?;
            client.query_one("SELECT id FROM note", &[])
        });
        stop(name);
        assert!(started.status.success(), "{name}: {started:?}");
        assert!(planted, "{name}: not from the template");
        assert_eq!(written.unwrap().get::<_, i32>(0), 7, "{name}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The data directories under `dir`: those holding a `PG_VERSION`.
fn data_dirs(dir: &Path) -> Vec<std::path::PathBuf> {
    if dir.join("PG_VERSION").is_file() {
        return vec![dir.to_path_buf()];
    }
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .flat_map(|entry| data_dirs(&entry.path()))
        .collect()
}
