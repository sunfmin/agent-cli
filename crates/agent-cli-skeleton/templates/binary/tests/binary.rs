//! The real binary: what it prints on stdout and how it exits.
// {{#serve}}
//!
//! With `{{env}}SERVER` set, every command runs on that server, the store
//! its own: `gate.sh` runs these tests again so, from the client build and
//! from the all-in-one build, and they answer as they do in-process.
// {{/serve}}

// {{#db|stream}}
use std::io::Write;
// {{/db|stream}}
// {{#db}}
use std::path::PathBuf;
// {{/db}}
// {{^db|stream}}
use std::process::Command;
// {{/db|stream}}
// {{#db|stream}}
use std::process::{Command, Stdio};
// {{/db|stream}}

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_{{name}}");
// {{#db}}

/// The environment variable that says where the store is.
const DB: &str = "{{env}}DB";

/// The kind of `add`'s answer, which `get` reads.
const ADDED: &str = "{{name}}.added";
// {{/db}}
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
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
// {{/db}}

/// The binary, to run with `args`.
// {{^db}}
fn binary(args: &[&str]) -> Command {
    let mut command = Command::new(BINARY);
    command.args(args);
    command
}
// {{/db}}
// {{#db}}
fn binary(store: &Store, args: &[&str]) -> Command {
    let mut command = Command::new(BINARY);
    command.args(args).env(DB, store.0.join("store.db"));
    command
}
// {{/db}}

/// Runs `command`: its stdout, as JSON, and its exit code.
fn run(mut command: Command) -> (serde_json::Value, i32) {
    let output = command.output().expect("the binary runs");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let answer = serde_json::from_str(&stdout).expect("one JSON object");
    (answer, output.status.code().expect("the binary exits"))
}
// {{#db|stream}}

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
// {{/db|stream}}

#[test]
fn doctor_answers_its_findings_and_exits_0() {
    // {{^db}}
    let answer = run(binary(&["doctor"]));
    // {{/db}}
    // {{#db}}
    let answer = run(binary(&Store::new("doctor"), &["doctor"]));
    // {{/db}}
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
    // {{^db}}
    let (answer, code) = run(binary(&["doctor", "--nope"]));
    // {{/db}}
    // {{#db}}
    let (answer, code) = run(binary(&Store::new("unknown"), &["doctor", "--nope"]));
    // {{/db}}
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
// {{#db}}

#[test]
fn db_export_answers_the_store_migrated() {
    let (answer, code) = run(binary(&Store::new("export"), &["db", "export"]));
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["version"], 1, "{answer}");
    assert!(answer["tables"]["entry"].is_array(), "{answer}");
}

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
    let export = || run(binary(&store, &["db", "export"])).0;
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

#[test]
fn get_reads_add_s_answer_and_refuses_another_kind() {
    let store = Store::new("get");
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let text = format!("get-{}-{nanos}", std::process::id());
    let output = binary(&store, &["add", &text]).output().expect("add runs");
    let added = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let (got, code) = lines(binary(&store, &["get", "-"]), &added);
    let added: serde_json::Value = serde_json::from_str(&added).expect("add's answer");
    let entry = serde_json::json!({ "id": added["id"], "text": text });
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
// {{/db}}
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
    // {{^db}}
    let command = binary(&["count", "--every", "1"]);
    // {{/db}}
    // {{#db}}
    let store = Store::new("count");
    let command = binary(&store, &["count", "--every", "1"]);
    // {{/db}}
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
