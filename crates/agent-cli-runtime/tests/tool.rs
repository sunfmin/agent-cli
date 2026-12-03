//! `notes` (`tests/bin/notes.rs`), a tool wired to agent-cli-runtime, run
//! as its binary: in its own process on its own store, and with `--server`
//! against a served copy of itself. Every command run both ways answers the
//! same JSON and exit code, and a job's runner is a process a test can kill.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use agent_cli_runtime::{REFUSED, Refusal, TIMED_OUT, serve::call};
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
            "job_step": [],
            "note": [
                {"id": 1, "text": "first", "done": 0},
                {"id": 2, "text": "second", "done": 0},
            ],
            "ran": [],
            "runtime_config": [{"key": "jobs.version", "value": "1"}],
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
         - `POST /db/export`: Answers the whole store as JSON.\n\
         - `POST /job/list`: Lists every job, oldest first, each as `job show` answers it.\n\
         - `POST /job/show`: Answers a job's state: its command, status, steps done and runner.\n\
         - `POST /job/wait`: Waits for a job to end and answers what its command answered.\n\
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
    let (refused, code) = via.run(&["job", "wait", job]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "job_cancelled");
    assert_eq!(refused["faults"][0]["fix"], "run the command again");
    assert_eq!(via.show(job)["status"], "cancelled");
    assert_eq!(via.run(&["job", "cancel", job]).0["changed"], false);

    let (done, _) = via.run(&["note", "import", "1", "--wait"]);
    assert_eq!(done, json!({"imported": [1]}));
    let (refused, code) = via.run(&["job", "cancel", "2"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "job_ended");
}

#[test]
fn job_follow_prints_each_state_then_the_answer() {
    let via = Via::local(&scratch("follow").join("notes.db"));
    let db = match &via {
        Via::Local(db) => db.clone(),
        Via::Served(_) => unreachable!(),
    };
    via.run(&["note", "import", "2", "--step-ms", "200"]);
    let output = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(["job", "follow", "1", "--db", &db])
        .output()
        .unwrap();
    let lines: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.last(), Some(&json!({"imported": [1, 2]})));
    let events = &lines[..lines.len() - 1];
    assert_eq!(events.last().unwrap()["event"]["status"], "done");
    assert!(events.iter().all(|line| line["event"]["job"] == "1"));
}
