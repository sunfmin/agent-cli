//! `notes` (`tests/bin/notes.rs`), a tool wired to agent-cli-runtime, run
//! as its binary: in its own process on its own store, and with `--server`
//! against a served copy of itself. Every command run both ways answers the
//! same JSON and exit code, and a job's runner is a process a test can kill.
//! A stream prints the same bytes both ways, in bounded memory however long
//! its stdin, and ends quietly when its reader closes it.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use agent_cli_runtime::{CANCEL_IRREVERSIBLE, REFUSED, Refusal, TIMED_OUT, serve::call};
use serde_json::{Value, json};

/// A runner's lease in these tests: a killed runner's job is lost this soon.
const LEASE_MS: &str = "500";

/// Runs `notes` with `args`: the last line it printed, as JSON, and its exit
/// code.
fn notes(args: &[&str]) -> (Value, u8) {
    let output = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(args)
        .env("NOTES_JOB_LEASE_MS", LEASE_MS)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let last = stdout.lines().last().unwrap_or_default();
    let answer = serde_json::from_str(last).unwrap_or_else(|_| Value::from(stdout.clone()));
    (answer, u8::try_from(output.status.code().unwrap()).unwrap())
}

/// A served copy of `notes`, killed when dropped.
struct Served {
    child: Child,
    url: String,
    resumed: Value,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Serves `notes` on store `db`, with `args` besides.
fn served(db: &Path, args: &[&str]) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(["serve", "--db", db.to_str().unwrap()])
        .args(args)
        .env("NOTES_JOB_LEASE_MS", LEASE_MS)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let answer: Value = serde_json::from_str(&line).unwrap();
    Served {
        child,
        url: answer["serving"].as_str().unwrap().to_owned(),
        resumed: answer["resumed"].clone(),
    }
}

/// Where a command runs: its own store, or a server.
enum Via {
    Local(String),
    Served(Served),
}

impl Via {
    fn local(db: &Path) -> Via {
        Via::Local(db.to_str().unwrap().to_owned())
    }

    /// Runs `notes` with `args` there.
    fn run(&self, args: &[&str]) -> (Value, u8) {
        let mut args = args.to_vec();
        match self {
            Via::Local(db) => args.extend(["--db", db]),
            Via::Served(served) => args.extend(["--server", &served.url]),
        }
        notes(&args)
    }

    /// Job `job` as `job show` answers it.
    fn show(&self, job: &str) -> Value {
        let (state, code) = self.run(&["job", "show", job]);
        assert_eq!(code, 0, "{state}");
        state
    }

    /// Waits until job `job`'s state passes `test`, at most ten seconds.
    fn until(&self, job: &str, test: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let state = self.show(job);
            if test(&state) {
                return state;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{state}");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "agent-cli-runtime-tool-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn in_process_and_served_answer_the_same() {
    let dir = scratch("same");
    let local = dir.join("local").join("notes.db");
    let remote = dir.join("remote").join("notes.db");
    let (here, there) = (Via::local(&local), Via::Served(served(&remote, &[])));
    let both = |args: &[&str]| {
        let (here, there) = (here.run(args), there.run(args));
        assert_eq!(here, there, "{args:?}");
        here
    };

    assert_eq!(
        both(&["note", "add", "first"]),
        (json!({"id": 1, "changed": true}), 0)
    );
    both(&["note", "add", "second"]);
    assert_eq!(
        both(&["note", "list"]),
        (json!({"notes": ["first", "second"]}), 0)
    );
    assert_eq!(
        both(&["db", "export"]).0,
        json!({"version": 3, "tables": {
            "job": [],
            "job_event": [],
            "job_step": [],
            "note": [
                {"id": 1, "text": "first", "done": 0},
                {"id": 2, "text": "second", "done": 0},
            ],
            "ran": [],
            "runtime_config": [{"key": "jobs.version", "value": "2"}],
        }})
    );

    // A newer binary wrote both stores: each refuses alike, and is not written.
    for db in [&local, &remote] {
        let connection = rusqlite::Connection::open(db).unwrap();
        connection.pragma_update(None, "user_version", 4).unwrap();
    }
    let (answer, code) = both(&["note", "add", "third"]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "store_newer");
    assert_eq!(
        answer["faults"][0]["fix"],
        "upgrade the tool to the version that wrote the store, then run the command again"
    );
}

#[test]
fn help_api_lists_a_path_per_command_from_clap_s_tree() {
    assert_eq!(
        notes(&["help", "api"]).0,
        "- `POST /note/add`: Adds a note.\n\
         - `POST /note/list`: Lists every note.\n\
         - `POST /note/import`: Imports notes, one step each: a job.\n\
         - `POST /note/attach`: Answers the file it is given, its bytes in hex.\n\
         - `POST /note/count`, a stream: Counts the lines and bytes of stdin: a stream.\n\
         - `POST /db/export`: Answers the whole store as JSON.\n\
         - `POST /job/list`: Lists every job, oldest first, each as `job show` answers it.\n\
         - `POST /job/show`: Answers a job's state: its command, status, steps done and runner.\n\
         - `POST /job/wait`: Waits for a job to end and answers what its command answered.\n\
         - `POST /job/follow`, a stream: Prints a job's events as its command emits them, then its answer: a stream.\n\
         - `POST /job/cancel`: Cancels a job.\n\
         - `POST /job/resume`: Resumes a lost job from its last checkpoint.\n"
    );
}

#[test]
fn serve_refuses_an_address_that_is_not_loopback() {
    let (answer, code) = notes(&["serve", "--listen", "0.0.0.0:7878"]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "not_loopback");
    let (answer, _) = notes(&["serve", "--listen", "localhost"]);
    assert_eq!(answer["faults"][0]["code"], "bad_listen");
}

#[test]
fn serve_refuses_a_port_another_process_holds() {
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let listen = held.local_addr().unwrap().to_string();
    let (answer, code) = notes(&["serve", "--listen", &listen]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "listen_failed");
}

#[test]
fn a_server_refuses_what_is_not_a_command_with_its_status() {
    let server = served(&scratch("refuses").join("notes.db"), &[]);
    let post = |path: &str, body: &str| {
        let mut response = ureq::post(format!("{}{path}", server.url))
            .config()
            .http_status_as_error(false)
            .build()
            .send(body)
            .unwrap();
        let body: Value =
            serde_json::from_str(&response.body_mut().read_to_string().unwrap()).unwrap();
        (
            response.status().as_u16(),
            body["faults"][0]["code"].clone(),
        )
    };
    assert_eq!(post("/note/delete", "{}"), (404, json!("unknown_path")));
    assert_eq!(post("/job/run", "{}"), (404, json!("unknown_path")));
    assert_eq!(post("/note/list", "not json"), (400, json!("bad_request")));
    assert_eq!(post("/note/count", "not json"), (400, json!("bad_request")));
    let mut get = ureq::get(format!("{}/note/list", server.url))
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap();
    assert_eq!(get.status().as_u16(), 404);
    assert!(
        get.body_mut()
            .read_to_string()
            .unwrap()
            .contains("no command answers GET /note/list")
    );
}

#[test]
fn a_client_refuses_a_server_it_cannot_reach_or_read() {
    let gone = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", gone.local_addr().unwrap());
    drop(gone);
    let (answer, code) = notes(&["note", "list", "--server", &url]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "unreachable");

    // A server that is not this tool's.
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", other.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = other.accept().unwrap();
        let mut request = [0; 1024];
        let _ = stream.read(&mut request).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello")
            .unwrap();
    });
    let request = json!({"command": "note_list"});
    let refusal = call::<_, Value>(&url, "/note/list", &request).unwrap_err();
    assert!(
        matches!(refusal, Refusal::BadAnswer { status: 200, .. }),
        "{refusal:?}"
    );
}

/// A job queued answers at once; waited, it answers what the same command
/// answers run quick, with its exit code; a wait past its timeout answers
/// its state, exit [`TIMED_OUT`].
fn a_job_answers_what_its_command_answers_quick(via: &Via, quick: &Via) {
    let ran_quick = quick.run(&["note", "import", "3", "--quick"]);
    assert_eq!(ran_quick, (json!({"imported": [1, 2, 3]}), 0));

    let (queued, code) = via.run(&["note", "import", "3"]);
    assert_eq!(
        (&queued["job"], &queued["status"], code),
        (&json!("1"), &json!("queued"), 0)
    );
    assert_eq!(via.run(&["job", "wait", "1"]), ran_quick);
    assert_eq!(via.run(&["note", "import", "3", "--wait"]), ran_quick);

    let (state, code) = via.run(&[
        "note",
        "import",
        "2",
        "--step-ms",
        "400",
        "--wait",
        "--timeout",
        "0",
    ]);
    assert_eq!(code, TIMED_OUT, "{state}");
    assert_eq!(
        (&state["job"], &state["timed_out"]),
        (&json!("3"), &json!(true))
    );
    assert_eq!(
        via.run(&["job", "wait", "3"]),
        (json!({"imported": [1, 2]}), 0)
    );

    let (refused, code) = via.run(&["job", "wait", "9"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "no_such_job");
    assert_eq!(
        refused["faults"][0]["fix"],
        "run `<name> job list` for the jobs there are"
    );
}

#[test]
fn a_job_waited_answers_what_its_command_answers_quick() {
    let dir = scratch("quick");
    let quick = Via::local(&dir.join("quick.db"));
    a_job_answers_what_its_command_answers_quick(&Via::local(&dir.join("local.db")), &quick);
}

#[test]
fn a_served_job_waited_answers_what_its_command_answers_quick() {
    let dir = scratch("served-quick");
    let quick = Via::local(&dir.join("quick.db"));
    let served = Via::Served(served(&dir.join("served.db"), &[]));
    a_job_answers_what_its_command_answers_quick(&served, &quick);
}

/// Kills the runner of job `job` once its first step is checkpointed.
#[cfg(unix)]
fn kill_in_its_second_step(via: &Via, job: &str) {
    let state = via.until(job, |state| state["steps"] == 1);
    let runner = state["runner"].to_string();
    assert!(
        Command::new("kill")
            .args(["-9", &runner])
            .status()
            .unwrap()
            .success()
    );
}

/// The steps `notes` ran, in order, from its store's export.
fn ran(via: &Via) -> Vec<Value> {
    let export = via.run(&["db", "export"]).0;
    export["tables"]["ran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["step"].clone())
        .collect()
}

/// A runner killed mid-step: its job is found lost once its lease passes,
/// and `job resume` finishes it from its last checkpoint, step 0 not run
/// again.
#[cfg(unix)]
fn a_killed_runner_s_job_resumes_from_its_last_checkpoint(via: &Via) {
    let (queued, _) = via.run(&["note", "import", "3", "--step-ms", "300"]);
    let job = queued["job"].as_str().unwrap();
    kill_in_its_second_step(via, job);
    let lost = via.until(job, |state| state["status"] == "lost");
    assert_eq!(lost["steps"], 1);

    let (refused, code) = via.run(&["job", "wait", job]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "job_lost");
    assert_eq!(
        refused["faults"][0]["fix"],
        format!("run `<name> job resume {job}`")
    );

    assert_eq!(
        via.run(&["job", "resume", job, "--wait"]),
        (json!({"imported": [1, 2, 3]}), 0)
    );
    let ran = ran(via);
    assert_eq!(ran.iter().filter(|step| **step == 0).count(), 1, "{ran:?}");
    assert_eq!(ran.last(), Some(&json!(2)), "{ran:?}");

    let (refused, code) = via.run(&["job", "resume", job]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "not_lost");
}

#[test]
#[cfg(unix)]
fn a_killed_runner_s_job_is_lost_and_resumed() {
    let db = scratch("lost").join("notes.db");
    a_killed_runner_s_job_resumes_from_its_last_checkpoint(&Via::local(&db));
}

#[test]
#[cfg(unix)]
fn a_killed_served_runner_s_job_is_lost_and_resumed() {
    let served = Via::Served(served(&scratch("served-lost").join("notes.db"), &[]));
    a_killed_runner_s_job_resumes_from_its_last_checkpoint(&served);
}

#[test]
#[cfg(unix)]
fn a_job_lost_in_a_step_that_cannot_be_repeated_fails_there() {
    let via = Via::local(&scratch("once").join("notes.db"));
    let (queued, _) = via.run(&["note", "import", "3", "--step-ms", "300", "--once"]);
    let job = queued["job"].as_str().unwrap();
    kill_in_its_second_step(&via, job);
    via.until(job, |state| state["status"] == "lost");
    let (refused, code) = via.run(&["job", "resume", job, "--wait"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "lost_unrepeatable");
    assert_eq!(
        refused["faults"][0]["fix"],
        "check whether that step happened, then run the command again"
    );
    assert_eq!(via.show(job)["status"], "failed");
}

#[test]
#[cfg(unix)]
fn serve_resumes_its_lost_jobs_when_it_starts() {
    let db = scratch("restart").join("notes.db");
    let local = Via::local(&db);
    let (queued, _) = local.run(&["note", "import", "2", "--step-ms", "300"]);
    let job = queued["job"].as_str().unwrap();
    kill_in_its_second_step(&local, job);
    local.until(job, |state| state["status"] == "lost");

    let server = served(&db, &[]);
    assert_eq!(server.resumed, json!([job]));
    let served = Via::Served(server);
    assert_eq!(
        served.run(&["job", "wait", job]),
        (json!({"imported": [1, 2]}), 0)
    );
}

/// With the cap at 1, a second job queues while the first runs, and the
/// first's runner takes it as it ends: no other process runs it.
fn a_second_job_waits_for_the_first(via: &Via, cap: &[&str]) {
    let submit = |args: &[&str]| {
        let mut args = args.to_vec();
        args.extend_from_slice(cap);
        via.run(&args).0["job"].as_str().unwrap().to_owned()
    };
    let first = submit(&["note", "import", "2", "--step-ms", "300"]);
    let runner = via.until(&first, |state| state["status"] == "running")["runner"].clone();
    let second = submit(&["note", "import", "1", "--step-ms", "300"]);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(via.show(&second)["status"], "queued");

    let running = via.until(&second, |state| state["status"] != "queued");
    assert_eq!(running["runner"], runner, "{running}");
    assert_eq!(
        via.run(&["job", "wait", &second]),
        (json!({"imported": [1]}), 0)
    );
    let (first, second) = (via.show(&first), via.show(&second));
    assert!(
        second["started"].as_i64() >= first["ended"].as_i64(),
        "{first} {second}"
    );
    assert_eq!(ran(via), vec![json!(0), json!(1), json!(0)]);
}

#[test]
fn with_the_cap_at_one_a_second_job_waits_for_the_first() {
    let db = scratch("cap").join("notes.db");
    a_second_job_waits_for_the_first(&Via::local(&db), &["--jobs", "1"]);
}

#[test]
fn with_a_served_cap_at_one_a_second_job_waits_for_the_first() {
    let served = Via::Served(served(
        &scratch("served-cap").join("notes.db"),
        &["--jobs", "1"],
    ));
    a_second_job_waits_for_the_first(&served, &[]);
}

#[test]
fn a_cap_that_is_not_a_number_above_0_is_refused() {
    let db = scratch("bad-cap").join("notes.db");
    let (refused, code) = Via::local(&db).run(&["note", "import", "1", "--jobs", "0"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "bad_cap");
    assert_eq!(
        refused["faults"][0]["fix"],
        "give a whole number above 0, such as 2"
    );
}

#[test]
fn a_job_cancelled_answers_job_cancelled() {
    let via = Via::local(&scratch("cancel").join("notes.db"));
    let (queued, _) = via.run(&["note", "import", "3", "--step-ms", "300"]);
    let job = queued["job"].as_str().unwrap();
    via.until(job, |state| state["status"] == "running");
    let (asked, code) = via.run(&["job", "cancel", job]);
    assert_eq!((&asked["changed"], code), (&json!(true), 0));
    // A cancel cannot be undone: it says so, and why.
    assert_eq!(asked["undo"], Value::Null, "{asked}");
    assert_eq!(asked["irreversible"], CANCEL_IRREVERSIBLE, "{asked}");
    let (refused, code) = via.run(&["job", "wait", job]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "job_cancelled");
    assert_eq!(refused["faults"][0]["fix"], "run the command again");
    assert_eq!(via.show(job)["status"], "cancelled");
    let (again, _) = via.run(&["job", "cancel", job]);
    assert_eq!(again["changed"], false);
    // Changing nothing, it answers no undo.
    assert!(
        again.get("undo").is_none() && again.get("irreversible").is_none(),
        "{again}"
    );

    let (done, _) = via.run(&["note", "import", "1", "--wait"]);
    assert_eq!(done, json!({"imported": [1]}));
    let (refused, code) = via.run(&["job", "cancel", "2"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "job_ended");
}

/// Runs `notes` with `args` there, `input` its stdin: all it printed, and
/// its exit code.
fn streamed(via: &Via, args: &[&str], input: &[u8]) -> (String, u8) {
    let mut args = args.to_vec();
    match via {
        Via::Local(db) => args.extend(["--db", db]),
        Via::Served(served) => args.extend(["--server", &served.url]),
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    let code = u8::try_from(output.status.code().unwrap()).unwrap();
    (String::from_utf8(output.stdout).unwrap(), code)
}

#[test]
fn a_stream_prints_the_same_bytes_here_and_served() {
    let dir = scratch("stream");
    let here = Via::local(&dir.join("local").join("notes.db"));
    let there = Via::Served(served(&dir.join("remote").join("notes.db"), &[]));
    let both = |args: &[&str], input: &[u8]| {
        let (here, there) = (streamed(&here, args, input), streamed(&there, args, input));
        assert_eq!(here, there, "{args:?}");
        here
    };

    assert_eq!(
        both(&["note", "count", "--every", "2"], b"a\nb\nc\nd\ne\n"),
        (
            "{\"event\":{\"lines\":2}}\n{\"event\":{\"lines\":4}}\n{\"bytes\":10,\"lines\":5}\n"
                .to_owned(),
            0
        )
    );

    // `job follow` streams the job's events from the store as they are kept,
    // then its answer.
    for via in [&here, &there] {
        via.run(&["note", "import", "2", "--step-ms", "200"]);
    }
    assert_eq!(
        both(&["job", "follow", "1"], b""),
        (
            "{\"event\":{\"imported\":1}}\n{\"event\":{\"imported\":2}}\n{\"imported\":[1,2]}\n"
                .to_owned(),
            0
        )
    );
    let (refused, code) = both(&["job", "follow", "9"], b"");
    assert_eq!(code, REFUSED);
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["faults"][0]["code"], "no_such_job");
}

/// How much of a stream's stdin [`a_large_stdin_streams_through_in_bounded_memory`]
/// sends, in MiB: `NOTES_STREAM_MIB`, else 128, which a process that held
/// it whole would show four times over the bound. 81920, more than the
/// 64 GiB of the host it was measured on, held 4224 KiB here and 7296 KiB
/// served.
fn stream_mib() -> u64 {
    std::env::var("NOTES_STREAM_MIB").map_or(128, |mib| mib.parse().unwrap())
}

/// The most memory a process of a stream may hold, in KiB: what one held
/// with 1 GiB through it, ~5 MiB here and ~7 MiB served, with room.
const STREAM_RSS_KIB: u64 = 32 * 1024;

/// The resident memory of process `pid` now, in KiB.
fn rss_kib(pid: u32) -> u64 {
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap_or(0)
}

/// Sends [`stream_mib`] MiB of 64-byte lines through `note count` there:
/// the most memory its process, and the server's when served, held.
fn count_through(via: &Via) -> u64 {
    let mut args = vec!["note", "count"];
    let (pids, place) = match via {
        Via::Local(db) => (vec![], ["--db", db]),
        Via::Served(served) => (vec![served.child.id()], ["--server", &served.url]),
    };
    args.extend(place);
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mib = stream_mib();
    let mut stdin = child.stdin.take().unwrap();
    let feeding = thread::spawn(move || {
        let block = [&[b'a'; 63][..], b"\n"].concat().repeat(16 * 1024);
        for _ in 0..mib {
            stdin.write_all(&block).unwrap();
        }
    });
    let pids = [pids, vec![child.id()]].concat();
    let mut peak = 0;
    while child.try_wait().unwrap().is_none() {
        peak = pids
            .iter()
            .map(|&pid| rss_kib(pid))
            .max()
            .unwrap()
            .max(peak);
        thread::sleep(Duration::from_millis(50));
    }
    feeding.join().unwrap();
    let output = child.wait_with_output().unwrap();
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        answer,
        json!({"bytes": mib * 1024 * 1024, "lines": mib * 16 * 1024})
    );
    peak
}

#[test]
fn a_large_stdin_streams_through_in_bounded_memory() {
    let dir = scratch("large");
    for via in [
        Via::local(&dir.join("notes.db")),
        Via::Served(served(&dir.join("served.db"), &[])),
    ] {
        let peak = count_through(&via);
        println!("{} MiB through, {peak} KiB held at most", stream_mib());
        assert!(
            peak < STREAM_RSS_KIB,
            "{} MiB through, {peak} KiB held",
            stream_mib()
        );
    }
}

#[test]
fn a_reader_closing_early_ends_quietly() {
    let dir = scratch("closed");
    let served = Via::Served(served(&dir.join("served.db"), &[]));
    for via in [Via::local(&dir.join("notes.db")), served] {
        let mut args = vec!["note", "count", "--every", "1"];
        match &via {
            Via::Local(db) => args.extend(["--db", db]),
            Via::Served(served) => args.extend(["--server", &served.url]),
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A stdin that never ends.
        let mut stdin = child.stdin.take().unwrap();
        thread::spawn(move || while stdin.write_all(b"line\n").is_ok() {});
        let mut first = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut first)
            .unwrap();
        assert_eq!(first, "{\"event\":{\"lines\":1}}\n");
        // The reader closed stdout, as `| head -1` does.
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "still running");
            thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(status.code(), Some(i32::from(REFUSED)));
        let mut stderr = String::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        assert_eq!(stderr, "");
        // A server whose client left goes on answering.
        assert_eq!(via.run(&["note", "list"]), (json!({"notes": []}), 0));
    }
}

/// `notes`'s limit of a file, `PHOTO_MAX`.
const PHOTO_MAX: usize = 1024 * 1024;

/// A file of every byte value, and the multipart boundary the client sends
/// first, so a part that holds it must not end there.
fn photo_bytes(len: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = (0..=255).cycle().take(len).collect();
    bytes.extend_from_slice(b"\r\n--agent-cli-file-boundary--\r\n");
    bytes
}

/// What `note attach` answers for the file `name` of `bytes`.
fn attached(name: &str, bytes: &[u8]) -> Value {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    json!({"part": "photo", "name": name, "content_type": "image/jpeg", "bytes": hex})
}

#[test]
fn a_file_reaches_handle_the_same_here_through_the_client_and_through_curl() {
    let dir = scratch("file");
    std::fs::create_dir_all(&dir).unwrap();
    let photo = dir.join("meal.jpg");
    let bytes = photo_bytes(200 * 1024);
    std::fs::write(&photo, &bytes).unwrap();
    let photo = photo.to_str().unwrap();
    let expected = (attached("meal.jpg", &bytes), 0);
    let here = Via::local(&dir.join("notes.db"));
    assert_eq!(here.run(&["note", "attach", "--photo", photo]), expected);
    let server = served(&dir.join("served.db"), &[]);
    let url = server.url.clone();
    let client = Via::Served(server);
    assert_eq!(client.run(&["note", "attach", "--photo", photo]), expected);
    let curl = Command::new("curl")
        .args(["-sS", "-w", "\n%{http_code}"])
        .args([
            "-F",
            r#"request={"command":"note_attach","photo":"photo"};type=application/json"#,
        ])
        .args(["-F", &format!("photo=@{photo};type=image/jpeg")])
        .arg(format!("{url}/note/attach"))
        .output()
        .unwrap();
    let stdout = String::from_utf8(curl.stdout).unwrap();
    let (body, status) = stdout.rsplit_once('\n').unwrap();
    assert_eq!(status, "200");
    assert_eq!(serde_json::from_str::<Value>(body).unwrap(), expected.0);
}

#[test]
fn a_file_over_the_limit_is_refused_here_and_through_the_client() {
    let dir = scratch("over");
    std::fs::create_dir_all(&dir).unwrap();
    let photo = dir.join("big.jpg");
    std::fs::write(&photo, vec![0; PHOTO_MAX + 1]).unwrap();
    let photo = photo.to_str().unwrap();
    let here = Via::local(&dir.join("notes.db"));
    let (answer, code) = here.run(&["note", "attach", "--photo", photo]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "too_large", "{answer}");
    let client = Via::Served(served(&dir.join("served.db"), &[]));
    assert_eq!(
        client.run(&["note", "attach", "--photo", photo]),
        (answer, code)
    );
    // One at the limit is taken.
    std::fs::write(dir.join("big.jpg"), vec![7; PHOTO_MAX]).unwrap();
    let (answer, code) = client.run(&["note", "attach", "--photo", photo]);
    assert_eq!((answer["name"].as_str(), code), (Some("big.jpg"), 0));
}

/// Posts to `path` of the server at `url` the headers `head` and then the
/// body `send` writes, from a thread of its own, until a write fails: the
/// response's status and JSON body, and how many bytes of the body went
/// out.
fn post_raw(
    url: &str,
    path: &str,
    head: &str,
    send: impl FnOnce(&mut dyn Write) -> u64 + Send + 'static,
) -> (u16, Value, u64) {
    let authority = url.strip_prefix("http://").unwrap();
    let socket = std::net::TcpStream::connect(authority).unwrap();
    let mut sending = socket.try_clone().unwrap();
    let head = format!("POST {path} HTTP/1.1\r\nHost: {authority}\r\n{head}\r\n");
    let sender = thread::spawn(move || {
        sending.write_all(head.as_bytes()).unwrap();
        send(&mut sending)
    });
    let mut reader = BufReader::new(&socket);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let status = line.split(' ').nth(1).unwrap().parse().unwrap();
    let mut length = 0;
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("Content-Length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    socket.shutdown(std::net::Shutdown::Both).unwrap();
    let sent = sender.join().unwrap();
    (status, serde_json::from_slice(&body).unwrap(), sent)
}

/// The start of a multipart body to `note attach`: its request, then the
/// head of the part `photo`.
fn multipart_head() -> Vec<u8> {
    let json = r#"{"command":"note_attach","photo":"photo"}"#;
    format!(
        "--b\r\nContent-Disposition: form-data; name=\"request\"\r\n\r\n{json}\r\n\
         --b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"big.jpg\"\r\n\r\n"
    )
    .into_bytes()
}

#[test]
fn an_upload_far_over_the_limit_is_refused_413_in_bounded_memory() {
    let server = served(&scratch("upload").join("served.db"), &[]);
    let pid = server.child.id();
    let multipart = "Content-Type: multipart/form-data; boundary=b\r\n";

    // A length past the limit is refused before a byte of the body is read.
    let head = format!("{multipart}Content-Length: {}\r\n", 4u64 << 30);
    let (status, answer, _) = post_raw(&server.url, "/note/attach", &head, |_| 0);
    assert_eq!(status, 413, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "too_large");

    // A chunked body, which says no length, is refused once the file is
    // past the limit, [`stream_mib`] MiB of it sent at most.
    let mib = stream_mib();
    let head = format!("{multipart}Transfer-Encoding: chunked\r\n");
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watched = std::sync::Arc::clone(&done);
    let watching = thread::spawn(move || {
        let mut peak = 0;
        while !watched.load(std::sync::atomic::Ordering::Relaxed) {
            peak = rss_kib(pid).max(peak);
            thread::sleep(Duration::from_millis(20));
        }
        peak
    });
    let (status, answer, sent) = post_raw(&server.url, "/note/attach", &head, move |out| {
        let chunk =
            |bytes: &[u8]| [format!("{:x}\r\n", bytes.len()).as_bytes(), bytes, b"\r\n"].concat();
        let mut sent = 0;
        if out.write_all(&chunk(&multipart_head())).is_err() {
            return sent;
        }
        let block = chunk(&vec![0; 64 * 1024]);
        for _ in 0..mib * 16 {
            if out.write_all(&block).is_err() {
                return sent;
            }
            sent += 64 * 1024;
        }
        sent
    });
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let peak = watching.join().unwrap().max(rss_kib(pid));
    assert_eq!(status, 413, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "too_large");
    assert_eq!(
        answer["faults"][0]["message"],
        format!("the file photo is larger than the {PHOTO_MAX} bytes it may be")
    );
    println!("{sent} of {mib} MiB sent, {peak} KiB held at most");
    assert!(sent < mib << 20, "the whole body went out: {sent}");
    assert!(peak < STREAM_RSS_KIB, "{peak} KiB held");
    // The server goes on answering.
    let client = Via::Served(server);
    assert_eq!(client.run(&["note", "list"]), (json!({"notes": []}), 0));
}
