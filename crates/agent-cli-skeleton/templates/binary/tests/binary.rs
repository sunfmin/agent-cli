//! The real binary: what it prints on stdout and how it exits.
// {{#serve}}
//!
//! With `{{env}}SERVER` set, every command runs on that server, the store
//! its own: `gate.sh` runs these tests again so, from the client build and
//! from the all-in-one build, and they answer as they do in-process.
// {{/serve}}

// {{#postgres}}
use agent_cli_runtime::cluster::Cluster;
// {{/postgres}}
// {{^db|postgres}}
// {{#stream}}
use std::io::Write;
// {{/stream}}
// {{/db|postgres}}
// {{#db|postgres}}
use std::io::{BufRead, BufReader, Write};
// {{/db|postgres}}
// {{#db}}
use std::path::PathBuf;
// {{/db}}
// {{#postgres}}
use std::path::Path;
// {{/postgres}}
// {{^db|postgres|stream}}
use std::process::Command;
// {{/db|postgres|stream}}
// {{#db|postgres|stream}}
use std::process::{Command, Stdio};
// {{/db|postgres|stream}}

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_{{name}}");
// {{#db|postgres}}

/// The environment variable that says where the store is.
const DB: &str = "{{env}}DB";

/// The kind of `add`'s answer, which `get` reads.
const ADDED: &str = "{{name}}.added";

/// The tool's name, the first word of each line of an `undo`.
const NAME: &str = "{{name}}";
// {{/db|postgres}}
// {{#session}}

/// The environment variable that holds the session signing keys, and a
/// test's: one key, 32 bytes in base64. A server has its own.
const KEYS: (&str, &str) = (
    "{{env}}SESSION_KEYS",
    "test=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=",
);
// {{/session}}
// {{#operators}}

/// The environment variable that holds the operator's credential a client
/// sends.
const OPERATOR_TOKEN: &str = "{{env}}OPERATOR_TOKEN";
// {{#session}}

/// `command` run with no operator's credential, as a user's client: none
/// in its environment, and no `optokens` on its `PATH`, where the client
/// would look for one next, which takes seconds to find none on a host
/// that has it.
fn without_operator(mut command: Command) -> Command {
    command.env_remove(OPERATOR_TOKEN).env("PATH", "");
    command
}
// {{/session}}
// {{/operators}}
// {{#db}}

/// A store of one test's own, in a directory removed when it ends; the
/// binary finds it by `{{env}}DB` (a server, by its own).
struct Store(PathBuf);

impl Store {
    fn new(test: &str) -> Store {
        let name = format!("{}-{test}-{}", env!("CARGO_PKG_NAME"), std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).expect("the store's directory");
        Store(dir)
    }

    /// Its file, as `{{env}}DB` holds it.
    fn db(&self) -> PathBuf {
        self.0.join("store.db")
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
// {{/db}}
// {{#postgres}}

/// A store of one test's own, a throwaway Postgres cluster stopped and
/// removed when it ends, which ../../tests/postgres.sh starts; the binary
/// finds it by `{{env}}DB` (a server, by its own).
struct Store(Cluster);

impl Store {
    fn new(test: &str) -> Store {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/postgres.sh");
        Store(Cluster::start(Path::new(script), test))
    }

    /// Its connection string, as `{{env}}DB` holds it.
    fn db(&self) -> String {
        self.0.url()
    }
}
// {{/postgres}}

/// The binary, to run with `args`.
// {{^db|postgres}}
fn binary(args: &[&str]) -> Command {
    let mut command = Command::new(BINARY);
    command.args(args);
    command
}
// {{/db|postgres}}
// {{#db|postgres}}
fn binary(store: &Store, args: &[&str]) -> Command {
    let mut command = Command::new(BINARY);
    command.args(args).env(DB, store.db());
    // {{#session}}
    command.env(KEYS.0, KEYS.1);
    // {{/session}}
    command
}
// {{/db|postgres}}

/// Runs `command`: its stdout, as JSON, and its exit code.
fn run(mut command: Command) -> (serde_json::Value, i32) {
    let output = command.output().expect("the binary runs");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let answer = serde_json::from_str(&stdout).expect("one JSON object");
    (answer, output.status.code().expect("the binary exits"))
}
// {{#db|postgres|stream}}

/// Runs `command` with `stdin`: each line of its stdout, as
/// JSON, and its exit code.
fn lines(mut command: Command, stdin: &str) -> (Vec<serde_json::Value>, i32) {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the binary runs");
    let mut input = child.stdin.take().expect("its stdin");
    input.write_all(stdin.as_bytes()).expect("stdin is written");
    drop(input);
    let output = child.wait_with_output().expect("the binary ends");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let lines = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"));
    let code = output.status.code().expect("the binary exits");
    (lines.collect(), code)
}
// {{/db|postgres|stream}}

#[test]
fn doctor_answers_its_findings_and_exits_0() {
    // {{^db|postgres}}
    let answer = run(binary(&["doctor"]));
    // {{/db|postgres}}
    // {{#db|postgres}}
    let answer = run(binary(&Store::new("doctor"), &["doctor"]));
    // {{/db|postgres}}
    assert_eq!(answer, (serde_json::json!({ "findings": [] }), 0));
}

#[test]
fn version_answers_the_release_it_was_built_as() {
    let output = Command::new(BINARY).arg("--version").output().unwrap();
    let version = option_env!("{{env}}RELEASE");
    let version = version.unwrap_or(env!("CARGO_PKG_VERSION"));
    let said = String::from_utf8(output.stdout).unwrap();
    let expected = format!("{{name}} {version}\n");
    assert_eq!((said, output.status.code()), (expected, Some(0)));
}

#[test]
fn an_unknown_argument_is_refused_with_its_fix_and_exits_2() {
    // {{^db|postgres}}
    let (answer, code) = run(binary(&["doctor", "--nope"]));
    // {{/db|postgres}}
    // {{#db|postgres}}
    let (answer, code) = run(binary(&Store::new("unknown"), &["doctor", "--nope"]));
    // {{/db|postgres}}
    assert_eq!(code, 2);
    assert_eq!(answer["faults"][0]["code"], "usage");
    assert!(
        answer["error"].as_str().unwrap().contains("--nope"),
        "{answer}"
    );
    assert!(
        answer["faults"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("--help"),
        "{answer}"
    );
}
// {{#db|postgres}}

/// The ids of the entries with `text` in `export`'s answer.
fn entries(export: &serde_json::Value, text: &str) -> Vec<serde_json::Value> {
    let rows = export["tables"]["entry"].as_array().expect("the entries");
    let rows = rows.iter().filter(|row| row["text"] == text);
    rows.map(|row| row["id"].clone()).collect()
}

#[test]
fn add_with_dry_run_answers_the_write_and_writes_nothing() {
    let store = Store::new("add");
    // Its own text: a server's store is shared by every test.
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("add-{}-{nanos}", std::process::id());
    let add = |dry_run: &[&str]| run(binary(&store, &[&["add", &text][..], dry_run].concat()));
    // `db export` answers the store migrated, its entries a table.
    let export = || {
        let (answer, code) = run(binary(&store, &["db", "export"]));
        assert_eq!(code, 0, "{answer}");
        // {{^support}}
        assert_eq!(answer["version"], 1, "{answer}");
        // {{/support}}
        // {{#support}}
        assert_eq!(answer["version"], 2, "{answer}");
        // {{/support}}
        assert!(answer["tables"]["entry"].is_array(), "{answer}");
        answer
    };
    let (dry, code) = add(&["--dry-run"]);
    assert_eq!((dry["changed"].as_bool(), code), (Some(true), 0), "{dry}");
    assert!(dry["id"].is_i64(), "{dry}");
    assert!(entries(&export(), &text).is_empty(), "a dry run wrote");
    let (written, code) = add(&[]);
    assert_eq!((written["changed"].as_bool(), code), (Some(true), 0));
    let there =
        serde_json::json!({ "kind": ADDED, "version": 1, "id": written["id"], "changed": false });
    assert_eq!(add(&["--dry-run"]), (there.clone(), 0));
    assert_eq!(add(&[]), (there, 0));
    assert_eq!(entries(&export(), &text), [written["id"].clone()]);
}

/// The rows of `export`'s answer with `text`, whole.
fn rows(export: &serde_json::Value, text: &str) -> Vec<serde_json::Value> {
    let rows = export["tables"]["entry"].as_array().expect("the entries");
    let rows = rows.iter().filter(|row| row["text"] == text);
    rows.cloned().collect()
}

/// Runs each command line of `answer`'s `undo` with a shell, this binary
/// for the tool's name: each line's answer and exit code.
fn undo(store: &Store, answer: &serde_json::Value) -> Vec<(serde_json::Value, i32)> {
    let lines = answer["undo"].as_array().expect("its undo");
    let line = |line: &serde_json::Value| {
        let line = line.as_str().expect("a command line");
        let args = line.strip_prefix(NAME).expect("a line of this tool");
        let mut command = Command::new("sh");
        command.args(["-c", &format!("\"$0\"{args}"), BINARY]);
        command.env(DB, store.db());
        run(command)
    };
    lines.iter().map(line).collect()
}

#[test]
fn a_write_s_undo_puts_the_store_back_as_it_was() {
    let store = Store::new("undo");
    // Its own text, with a quote its undo must keep, and an id no other
    // test's entry takes: a server's store is shared by every test.
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("it's -undo-{}-{nanos}", std::process::id());
    let id = ((1i64 << 40) + i64::from(std::process::id())).to_string();
    let export = || rows(&run(binary(&store, &["db", "export"])).0, &text);
    // A write and its dry run, which answers the same, `undo` and all.
    let write = |command: &str, args: &[&str]| {
        let dry = [&[command, "--dry-run"][..], args].concat();
        let dry = run(binary(&store, &dry));
        let written = run(binary(&store, &[&[command][..], args].concat()));
        assert_eq!(dry, written, "a dry run answers what its write does");
        assert_eq!(written.1, 0, "{}", written.0);
        written.0
    };
    let undone = |answer: &serde_json::Value| {
        for (answer, code) in undo(&store, answer) {
            assert_eq!(
                (answer["changed"].as_bool(), code),
                (Some(true), 0),
                "{answer}"
            );
        }
    };
    let before = export();
    let added = write("add", &["--id", &id, "--", &text]);
    let remove = format!("{NAME} remove {id}");
    assert_eq!(added["undo"], serde_json::json!([remove]));
    let after_add = export();
    let removed = write("remove", &[&id]);
    assert_eq!(removed["changed"], true, "{removed}");
    assert_eq!(export(), before);
    undone(&removed);
    assert_eq!(export(), after_add, "remove's undo puts the entry back");
    undone(&added);
    assert_eq!(export(), before, "add's undo removes the entry");
    // A write that changed nothing answers no undo.
    let again = write("remove", &[&id]);
    assert_eq!(
        (again["changed"].as_bool(), again.get("undo")),
        (Some(false), None)
    );
}

#[test]
fn get_reads_add_s_answer_and_refuses_another_kind() {
    let store = Store::new("get");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("get-{}-{nanos}", std::process::id());
    let output = binary(&store, &["add", &text]).output().expect("add runs");
    let added = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let (got, code) = lines(binary(&store, &["get", "-"]), &added);
    let added: serde_json::Value = serde_json::from_str(&added).expect("add's answer");
    let cursor = got[0]["cursor"].clone();
    assert!(cursor.is_string(), "{got:?}");
    let entry = serde_json::json!({ "id": added["id"], "text": text, "cursor": cursor });
    assert_eq!((got, code), (vec![entry], 0), "{added}");
    let other =
        serde_json::json!({ "kind": "other.added", "version": 1, "id": 1, "changed": true });
    let (refused, code) = lines(binary(&store, &["get", "-"]), &other.to_string());
    let refusal = (refused[0]["faults"][0]["code"].clone(), code);
    assert_eq!(
        refusal,
        (serde_json::json!("unknown_kind"), 1),
        "{refused:?}"
    );
}

/// Whether these tests run on a server, whose store every test shares.
fn served() -> bool {
    std::env::var_os("{{env}}SERVER").is_some()
}

/// `changes`'s answer to `args`, its changes of `entry` alone: each
/// `(from, to)`. A change is the entry's by its id and its text, since a
/// served store every test shares hands a removed entry's id to the next
/// test's add.
fn changes_of(
    store: &Store,
    args: &[&str],
    entry: &serde_json::Value,
) -> (serde_json::Value, Vec<serde_json::Value>) {
    let (answer, code) = run(binary(store, &[&["changes"][..], args].concat()));
    assert_eq!(code, 0, "{answer}");
    let changes = answer["changes"].as_array().expect("its changes");
    let id = entry["id"].to_string();
    let ours = changes
        .iter()
        .filter(|change| change["kind"] == "entry" && change["id"] == id.as_str())
        .filter(|change| [&change["from"], &change["to"]].contains(&entry))
        .map(|change| serde_json::json!([change["from"], change["to"]]))
        .collect();
    (answer, ours)
}

#[test]
fn a_read_answers_its_cursor_and_changes_since_it_answers_each_write_after_once() {
    let store = Store::new("changes");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("changes-{}-{nanos}", std::process::id());
    let (exported, code) = run(binary(&store, &["db", "export"]));
    assert_eq!(code, 0, "{exported}");
    let before = exported["cursor"]
        .as_str()
        .expect("export's cursor")
        .to_owned();
    // A dry run, a write and a write that changed nothing: only the
    // write appends a change.
    run(binary(&store, &["add", "--dry-run", &text]));
    let (added, code) = run(binary(&store, &["add", &text]));
    assert_eq!(code, 0, "{added}");
    let (again, _) = run(binary(&store, &["add", &text]));
    assert_eq!(again["changed"], false, "{again}");
    let id = added["id"].clone();
    let entry = serde_json::json!({ "id": id, "text": text });
    let (since_export, ours) = changes_of(&store, &["--since", &before], &entry);
    assert_eq!(ours, [serde_json::json!([null, entry])], "{since_export}");

    // A read, then a write after it: `changes --since` the read's cursor
    // answers that write, and `--since` its own cursor none of it.
    let added = serde_json::json!({ "kind": ADDED, "version": 1, "id": id, "changed": false });
    let (got, code) = lines(binary(&store, &["get", "-"]), &added.to_string());
    assert_eq!(code, 0, "{got:?}");
    let read = got[0]["cursor"].as_str().expect("get's cursor").to_owned();
    let id_arg = id.to_string();
    run(binary(&store, &["remove", "--dry-run", &id_arg]));
    let (removed, code) = run(binary(&store, &["remove", &id_arg]));
    assert_eq!((removed["changed"].as_bool(), code), (Some(true), 0));
    let (page, ours) = changes_of(&store, &["--since", &read, "--kind", "entry"], &entry);
    assert_eq!(ours, [serde_json::json!([entry, null])], "{page}");
    let cursor = page["cursor"].as_str().expect("its cursor");
    let (next, ours) = changes_of(&store, &["--since", cursor], &entry);
    assert!(ours.is_empty(), "{next}");
    if !served() {
        assert_eq!(page["changes"].as_array().map(Vec::len), Some(1), "{page}");
        assert_eq!(next["changes"], serde_json::json!([]), "{next}");
    }
    let (refused, code) = run(binary(&store, &["changes", "--since", "soon"]));
    assert_eq!(
        (refused["faults"][0]["code"].clone(), code),
        (serde_json::json!("bad_cursor"), 1)
    );
}

#[test]
fn changes_follow_prints_a_write_within_a_poll_and_its_reader_ends_it() {
    let store = Store::new("follow");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("follow-{}-{nanos}", std::process::id());
    let (exported, _) = run(binary(&store, &["db", "export"]));
    let since = exported["cursor"].as_str().expect("export's cursor");
    let mut child = binary(
        &store,
        &["changes", "--follow", "--kind", "entry", "--since", since],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("the binary runs");
    let (sent, received) = std::sync::mpsc::channel();
    let stdout = BufReader::new(child.stdout.take().expect("its stdout"));
    let reader = std::thread::spawn(move || {
        for line in stdout.lines() {
            let line: serde_json::Value =
                serde_json::from_str(&line.expect("a line")).expect("a JSON line");
            if sent.send(line).is_err() {
                break;
            }
        }
    });
    let (added, code) = run(binary(&store, &["add", &text]));
    assert_eq!(code, 0, "{added}");
    let written = std::time::Instant::now();
    // The change is this entry's by its id and its text: a served store
    // every test shares hands a removed entry's id to the next test's add.
    let entry = serde_json::json!({ "id": added["id"], "text": text });
    loop {
        let line = received
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a change within 10 s");
        if line["event"]["to"] == entry {
            break;
        }
    }
    // Read every 20 ms: a second is many polls, and a server's round trip.
    assert!(
        written.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        written.elapsed()
    );
    // Its reader closes it, as `| head -1` does: it stops at the change
    // it cannot print, quietly. The reader's thread closes its end once it
    // reads a line no one takes: a change each 100 ms comes to both.
    drop(received);
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("its status") {
            break status;
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(30),
            "still running"
        );
        let next = format!("{text}-{}", start.elapsed().as_millis());
        run(binary(&store, &["add", &next]));
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    reader.join().expect("the reader ends");
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().expect("its stderr"), &mut stderr)
        .expect("stderr is read");
    assert_eq!((status.code(), stderr.as_str()), (Some(1), ""));
}
// {{/db|postgres}}
// {{#jobs}}

/// `fill --wait`'s answer: the two entries' ids.
fn filled(answer: &serde_json::Value) -> Vec<i64> {
    let ids = answer["filled"].as_array().expect("filled");
    ids.iter().map(|id| id.as_i64().expect("an id")).collect()
}

#[test]
fn fill_with_wait_answers_the_entry_of_each_step() {
    let (answer, code) = run(binary(&Store::new("fill-wait"), &["fill", "--wait"]));
    assert_eq!(code, 0, "{answer}");
    assert_eq!(filled(&answer).len(), 2, "{answer}");
}

#[test]
fn fill_answers_its_job_queued_and_job_follow_prints_each_step() {
    let store = Store::new("fill-follow");
    let (queued, code) = run(binary(&store, &["fill"]));
    assert_eq!(code, 0, "{queued}");
    assert_eq!(queued["status"], "queued", "{queued}");
    let job = queued["job"].as_str().expect("its id");
    let (lines, code) = lines(binary(&store, &["job", "follow", job]), "");
    assert_eq!(code, 0, "{lines:?}");
    let ids = filled(lines.last().expect("its answer"));
    let events: Vec<_> = ids
        .iter()
        .map(|id| serde_json::json!({ "event": { "entry": id } }))
        .collect();
    assert_eq!(lines[..lines.len() - 1], events[..], "{lines:?}");
    let (waited, code) = run(binary(&store, &["job", "wait", job]));
    assert_eq!((filled(&waited), code), (ids, 0), "{waited}");
}
// {{/jobs}}
// {{#stream}}

#[test]
fn count_prints_an_event_each_line_then_its_answer() {
    // {{^db|postgres}}
    let command = binary(&["count", "--every", "1"]);
    // {{/db|postgres}}
    // {{#db|postgres}}
    let store = Store::new("count");
    let command = binary(&store, &["count", "--every", "1"]);
    // {{/db|postgres}}
    let (lines, code) = lines(command, "a\nb\n");
    assert_eq!(code, 0, "{lines:?}");
    assert_eq!(
        lines,
        [
            serde_json::json!({ "event": { "lines": 1 } }),
            serde_json::json!({ "event": { "lines": 2 } }),
            serde_json::json!({ "lines": 2, "bytes": 4 }),
        ]
    );
}
// {{/stream}}
// {{#session}}

#[test]
fn a_refresh_token_used_twice_ends_its_session() {
    let store = Store::new("session");
    // {{^operators}}
    if std::env::var_os("{{env}}SERVER").is_some() {
        // Served, the pattern's login is the operator's alone, and the
        // caller is the user of the token `gate.sh` issued.
        let (refused, code) = run(binary(&store, &["login", "--user", "ada"]));
        let refusal = (refused["faults"][0]["code"].clone(), code);
        assert_eq!(refusal, (serde_json::json!("forbidden"), 1), "{refused}");
        let (whoami, code) = run(binary(&store, &["whoami"]));
        assert!(whoami["whoami"]["user"].is_string(), "{whoami}");
        assert_eq!(code, 0);
        return;
    }
    // {{/operators}}
    // {{#operators}}
    // Served, the caller is the operator of the credential `gate.sh`
    // issued, whose role may log a user in.
    // {{/operators}}
    let (issued, code) = run(binary(&store, &["login", "--user", "ada"]));
    assert_eq!(
        (issued["user"].as_str(), code),
        (Some("ada"), 0),
        "{issued}"
    );
    let refresh = issued["refresh"].as_str().expect("its refresh token");
    let args = ["session", "refresh", "--refresh", refresh];
    let refreshed = || run(binary(&store, &args));
    let (next, code) = refreshed();
    assert_eq!((next["user"].as_str(), code), (Some("ada"), 0), "{next}");
    assert_ne!(next["refresh"], issued["refresh"]);
    let (reused, code) = refreshed();
    let refusal = (reused["faults"][0]["code"].clone(), code);
    assert_eq!(
        refusal,
        (serde_json::json!("refresh_reused"), 1),
        "{reused}"
    );
    let whoami = run(binary(&store, &["whoami"]));
    assert_eq!(whoami, (serde_json::json!({ "whoami": "operator" }), 0));
    // {{#operators}}
    if std::env::var_os("{{env}}SERVER").is_some() {
        // Without an operator's credential, the caller is the user its
        // access token names: the server takes either.
        let access = next["access"].as_str().expect("its access token");
        let user = without_operator(binary(&store, &["whoami", "--token", access]));
        let whoami = serde_json::json!({ "whoami": { "user": "ada" } });
        assert_eq!(run(user), (whoami, 0));
    }
    // {{/operators}}
}

/// A refresh token is base64url, so about 1 in 64 starts with `-`: it is
/// still `--refresh`'s value, and reaches the refresh, not a usage error.
#[test]
fn a_refresh_token_that_starts_with_a_dash_reaches_the_session() {
    let store = Store::new("session-dash");
    for verb in ["refresh", "logout"] {
        let answer = run(binary(&store, &["session", verb, "--refresh", "-Vx_1"]));
        let refusal = (answer.0["faults"][0]["code"].clone(), answer.1);
        let expected = (serde_json::json!("bad_credential"), 1);
        assert_eq!(refusal, expected, "session {verb}: {}", answer.0);
    }
}
// {{/session}}
// {{#operators}}

/// The code of `answer`'s first fault, and the exit code.
fn refusal(answer: &(serde_json::Value, i32)) -> (serde_json::Value, i32) {
    (answer.0["faults"][0]["code"].clone(), answer.1)
}

#[test]
fn a_write_is_audited_and_purge_is_planned_then_confirmed() {
    let store = Store::new("purge");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("purge-{}-{nanos}", std::process::id());
    let (added, code) = run(binary(&store, &["add", &text]));
    assert_eq!(code, 0, "{added}");
    let (audit, code) = run(binary(&store, &["operator", "audit"]));
    assert_eq!(code, 0, "{audit}");
    let rows = audit["rows"].as_array().expect("its rows");
    let audited = rows.iter().any(|row| {
        let request = row["request"].as_str().expect("its request");
        row["command"] == "/add" && request.contains(&text)
    });
    assert!(audited, "the write is not in the audit: {audit}");
    let id = added["id"].to_string();
    let export = || entries(&run(binary(&store, &["db", "export"])).0, &text);
    let (planned, code) = run(binary(&store, &["purge", &id]));
    assert_eq!(
        (planned["changed"].as_bool(), code),
        (Some(false), 0),
        "{planned}"
    );
    assert_eq!(planned["plan"]["purged"], added["id"], "{planned}");
    assert_eq!(export(), [added["id"].clone()], "a plan removed the entry");
    let plan = planned["plan_id"].as_str().expect("its plan's id");
    let confirmed = run(binary(&store, &["purge", &id, "--confirm", plan]));
    assert_eq!(confirmed, (planned["plan"].clone(), 0));
    assert!(export().is_empty(), "the confirmed plan left the entry");
    let again = run(binary(&store, &["purge", &id, "--confirm", plan]));
    assert_eq!(refusal(&again), (serde_json::json!("plan_used"), 1));
}

#[test]
fn a_role_below_what_a_command_needs_is_refused() {
    let store = Store::new("roles");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let operator = format!("reader-{}-{nanos}", std::process::id());
    let issue = [
        "operator",
        "issue",
        "--operator",
        &operator,
        "--role",
        "reader",
    ];
    let (issued, code) = run(binary(&store, &issue));
    assert_eq!(code, 0, "{issued}");
    if std::env::var_os("{{env}}SERVER").is_none() {
        // In this process the caller is this machine's operator, with the
        // highest role: only a server reads a credential.
        return;
    }
    let token = issued["token"].as_str().expect("its token");
    let as_reader = |args: &[&str]| {
        let mut command = binary(&store, args);
        command.env(OPERATOR_TOKEN, token);
        run(command)
    };
    let refused = as_reader(&["add", &operator]);
    assert_eq!(refusal(&refused), (serde_json::json!("role_needed"), 1));
    assert_eq!(as_reader(&["doctor"]).1, 0, "a reader may read");
}
// {{/operators}}
// {{#support}}

/// A name of this run's own: a server's store is shared by every test.
fn unique(name: &str) -> String {
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    format!("{name}-{}-{nanos}", std::process::id())
}

/// A user's access token, its session issued by the operator of the
/// credential `gate.sh` issued, whose role may log a user in.
fn session(store: &Store, user: &str) -> String {
    let (issued, code) = run(binary(store, &["login", "--user", user]));
    assert_eq!(code, 0, "{issued}");
    issued["access"]
        .as_str()
        .expect("its access token")
        .to_owned()
}

/// The binary run as the user whose access token is `access`, with no
/// operator's credential.
fn as_user(store: &Store, access: &str, args: &[&str]) -> (serde_json::Value, i32) {
    run(without_operator(binary(
        store,
        &[args, &["--token", access]].concat(),
    )))
}

/// `user`'s inbox, as they read it.
fn inbox(store: &Store, access: &str) -> serde_json::Value {
    let (inbox, code) = as_user(store, access, &["support", "inbox"]);
    assert_eq!(code, 0, "{inbox}");
    inbox
}

/// The pushes the tool's `push` table holds for `user`.
fn pushes(store: &Store, user: &str) -> usize {
    let (export, code) = run(binary(store, &["db", "export"]));
    assert_eq!(code, 0, "{export}");
    let rows = export["tables"]["push"].as_array().expect("the pushes");
    rows.iter().filter(|row| row["user_id"] == user).count()
}

/// `user`'s feedback, with two screenshots and a diagnostics file: the
/// ticket it opened.
fn feedback(store: &Store, access: &str, text: &str) -> i64 {
    let dir = std::env::temp_dir().join(unique("feedback"));
    std::fs::create_dir_all(&dir).expect("the files' directory");
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("a file");
        path.to_str().expect("a UTF-8 path").to_owned()
    };
    let (one, two) = (
        file("one.png", b"\x89PNG one"),
        file("two.png", b"\x89PNG two"),
    );
    let log = file("log.txt", b"the app's log");
    let args = ["support", "feedback", "--text", text, "--screenshot", &one];
    let args = [&args[..], &["--screenshot", &two, "--diagnostics", &log]].concat();
    let (submitted, code) = as_user(store, access, &args);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "{submitted}");
    assert_eq!(submitted["attachments"], 3, "{submitted}");
    submitted["submitted"].as_i64().expect("its ticket")
}

#[test]
fn a_reply_is_planned_then_reaches_the_inbox_and_the_push_once() {
    if std::env::var_os("{{env}}SERVER").is_none() {
        // In this process the caller is this machine's operator: a user's
        // feedback and inbox are a server's, which reads their session.
        return;
    }
    let store = Store::new("support-reply");
    let ada = unique("ada");
    let access = session(&store, &ada);
    let text = unique("the scale reads twice");
    let ticket = feedback(&store, &access, &text).to_string();

    // A reader sees what the user gave masked.
    let reader = unique("reader");
    let issue = [
        "operator",
        "issue",
        "--operator",
        &reader,
        "--role",
        "reader",
    ];
    let (issued, code) = run(binary(&store, &issue));
    assert_eq!(code, 0, "{issued}");
    let mut show = binary(&store, &["support", "show", "--ticket", &ticket]);
    show.env(OPERATOR_TOKEN, issued["token"].as_str().expect("its token"));
    let (shown, code) = run(show);
    assert_eq!(code, 0, "{shown}");
    assert_eq!(shown["ticket"]["text"], "[redacted]", "{shown}");
    assert_eq!(
        shown["ticket"]["attachments"].as_array().map(Vec::len),
        Some(3)
    );

    // Without --confirm, a reply answers its plan: no inbox, no push.
    let reply = [
        "support",
        "reply",
        "--ticket",
        &ticket,
        "--text",
        "Fixed in 1.2",
    ];
    let (planned, code) = run(binary(&store, &reply));
    assert_eq!(
        (planned["changed"].as_bool(), code),
        (Some(false), 0),
        "{planned}"
    );
    assert_eq!(planned["plan"]["user"], ada.as_str(), "{planned}");
    let empty = serde_json::json!({ "messages": [], "unread": 0 });
    assert_eq!(inbox(&store, &access), empty);
    assert_eq!(pushes(&store, &ada), 0, "a plan queued a push");

    // With it, the reply reaches the inbox once and the push once.
    let plan = planned["plan_id"].as_str().expect("its plan's id");
    let confirm = [&reply[..], &["--confirm", plan]].concat();
    assert_eq!(run(binary(&store, &confirm)), (planned["plan"].clone(), 0));
    let again = run(binary(&store, &confirm));
    assert_eq!(refusal(&again), (serde_json::json!("plan_used"), 1));
    let inbox = inbox(&store, &access);
    let messages = inbox["messages"].as_array().expect("its messages");
    assert_eq!(messages.len(), 1, "{inbox}");
    assert_eq!(messages[0]["kind"], "reply", "{inbox}");
    assert_eq!(messages[0]["text"], "Fixed in 1.2", "{inbox}");
    assert_eq!(pushes(&store, &ada), 1);
}

#[test]
fn a_user_reads_only_their_own_inbox_and_its_read_state_is_kept() {
    if std::env::var_os("{{env}}SERVER").is_none() {
        // A user's inbox is a server's: see the test above.
        return;
    }
    let store = Store::new("support-inbox");
    let (ada, bob) = (unique("ada"), unique("bob"));
    let (access, other) = (session(&store, &ada), session(&store, &bob));
    let ticket = feedback(&store, &access, "it crashes").to_string();
    let reply = [
        "support",
        "reply",
        "--ticket",
        &ticket,
        "--text",
        "Look again",
    ];
    let (planned, _) = run(binary(&store, &reply));
    let plan = planned["plan_id"].as_str().expect("its plan's id");
    let (_, code) = run(binary(&store, &[&reply[..], &["--confirm", plan]].concat()));
    assert_eq!(code, 0);
    let message = inbox(&store, &access)["messages"][0]["id"].to_string();

    // Another user reads no inbox but their own, nor marks its message.
    let theirs = as_user(&store, &other, &["support", "inbox", "--user", &ada]);
    assert_eq!(refusal(&theirs), (serde_json::json!("forbidden"), 1));
    let mark = ["support", "read", "--message", &message];
    let marked = as_user(&store, &other, &mark);
    assert_eq!(refusal(&marked), (serde_json::json!("no_message"), 1));
    assert_eq!(inbox(&store, &other)["unread"], 0);

    // Its user marks it read: kept, and the unread count follows.
    assert_eq!(inbox(&store, &access)["unread"], 1);
    let (read, code) = as_user(&store, &access, &mark);
    assert_eq!((read["changed"].as_bool(), code), (Some(true), 0), "{read}");
    let after = inbox(&store, &access);
    assert_eq!(
        (
            after["unread"].clone(),
            after["messages"][0]["read"].clone()
        ),
        (serde_json::json!(0), serde_json::json!(true))
    );
    let (again, code) = as_user(&store, &access, &mark);
    assert_eq!(
        (again["changed"].as_bool(), code),
        (Some(false), 0),
        "{again}"
    );
}
// {{/support}}
// {{#serve}}

/// Only a build with `serve` or `remote` has the HTTP API: `gate.sh` runs it
/// from both.
#[cfg(any(feature = "serve", feature = "remote"))]
#[test]
fn help_openapi_has_each_path_help_api_lists_and_no_other() {
    let api = Command::new(BINARY).args(["help", "api"]).output().unwrap();
    let api = String::from_utf8(api.stdout).unwrap();
    let mut listed: Vec<&str> = api
        .lines()
        .filter_map(|line| line.strip_prefix("- `POST "))
        .filter_map(|line| line.split('`').next())
        .collect();
    listed.sort_unstable();
    let mut openapi = Command::new(BINARY);
    openapi.args(["help", "openapi"]);
    let (openapi, code) = run(openapi);
    let paths = openapi["paths"].as_object().expect("its paths");
    let paths: Vec<&str> = paths.keys().map(String::as_str).collect();
    assert_eq!((paths, code), (listed, 0));
    assert_eq!(openapi["openapi"], "3.1.0");
    let schemas = &openapi["components"]["schemas"];
    assert!(schemas["Request"]["oneOf"].is_array());
    assert!(schemas["Answer"]["anyOf"].is_array());
    // {{#operators}}
    // Each command takes an operator's credential, and names its role.
    let scheme = &openapi["components"]["securitySchemes"]["operator"];
    assert_eq!(scheme["name"], "X-Operator-Token");
    let purge = &openapi["paths"]["/purge"]["post"];
    assert_eq!(purge["security"][0]["operator"], serde_json::json!([]));
    assert_eq!(purge["x-role"], "admin");
    assert_eq!(openapi["paths"]["/add"]["post"]["x-role"], "support");
    // {{/operators}}
}
// {{/serve}}
