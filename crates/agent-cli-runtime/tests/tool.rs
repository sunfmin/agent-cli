//! `notes` (`tests/bin/notes.rs`), a tool wired to agent-cli-runtime, run
//! as its binary: in its own process on its own store, and with `--server`
//! against a served copy of itself. Every command run both ways answers the
//! same JSON and exit code, and a job's runner is a process a test can kill.
//! A stream prints the same bytes both ways, in bounded memory however long
//! its stdin, and ends quietly when its reader closes it. Each test of
//! jobs runs twice, on SQLite and on Postgres, a cluster of its own.

mod cluster;
mod stop;

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use agent_cli_runtime::{
    CANCEL_IRREVERSIBLE, REFUSED, Refusal, Refused, TIMED_OUT, serve::call, stream,
};
use cluster::Cluster;
use serde_json::{Value, json};

/// A runner's lease in these tests: a killed runner's job is lost this soon.
/// A live runner beats every third of it, so a beat may come 4 s late before
/// a job no test killed is read as lost; at 500 ms, a host at load 33–45
/// lost such jobs.
const LEASE_MS: &str = "6000";

/// How long [`Via::until`] waits for a state before it fails: past a lease,
/// with room for a loaded host. A test decides on states, never on this.
const UNTIL: Duration = Duration::from_secs(60);

/// A store `notes` runs on: a SQLite file, or a Postgres cluster.
enum Db {
    Sqlite(PathBuf),
    Postgres(Cluster),
}

impl Db {
    /// The SQLite store at `path`.
    fn at(path: &Path) -> Db {
        Db::Sqlite(path.to_owned())
    }

    /// Its `--db`.
    fn db(&self) -> String {
        match self {
            Db::Sqlite(path) => path.to_str().unwrap().to_owned(),
            Db::Postgres(cluster) => cluster.url(),
        }
    }

    /// Makes it a store that does not answer: SQLite's file overwritten
    /// with what is not a database, Postgres's cluster stopped.
    fn break_down(&self) {
        match self {
            Db::Sqlite(path) => std::fs::write(path, [b'x'; 4096]).unwrap(),
            Db::Postgres(cluster) => cluster.stop(),
        }
    }

    /// Its `NOTES_STORE`.
    fn store(&self) -> &'static str {
        match self {
            Db::Sqlite(_) => "sqlite",
            Db::Postgres(_) => "postgres",
        }
    }
}

/// Defines, for each test `name` that takes a [`Db`], a module of two
/// tests: `sqlite`, on a store of its own, and `postgres`, on a cluster of
/// its own.
macro_rules! on_each_store {
    ($($(#[$attr:meta])* $name:ident),* $(,)?) => {$(
        $(#[$attr])*
        mod $name {
            #[test]
            fn sqlite() {
                let db = super::scratch(stringify!($name)).join("notes.db");
                super::$name(&super::Db::at(&db));
            }

            #[test]
            fn postgres() {
                super::$name(&super::Db::Postgres(super::cluster::start(stringify!($name))));
            }
        }
    )*};
}

/// Runs `notes` with `args`: the last line it printed, as JSON, and its exit
/// code.
fn notes(args: &[&str]) -> (Value, u8) {
    notes_on("sqlite", args)
}

/// Runs `notes` on a store of kind `store` with `args`, as [`notes`].
fn notes_on(store: &str, args: &[&str]) -> (Value, u8) {
    let output = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(args)
        .env("NOTES_JOB_LEASE_MS", LEASE_MS)
        .env("NOTES_STORE", store)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let last = stdout.lines().last().unwrap_or_default();
    let answer = serde_json::from_str(last).unwrap_or_else(|_| Value::from(stdout.clone()));
    (answer, u8::try_from(output.status.code().unwrap()).unwrap())
}

/// A served copy of `notes`, stopped when dropped.
struct Served {
    child: Child,
    url: String,
    resumed: Value,
    store: &'static str,
}

impl Drop for Served {
    fn drop(&mut self) {
        stop::stop(&mut self.child);
    }
}

/// Serves `notes` on store `db`, with `args` besides.
fn served(db: &Db, args: &[&str]) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(["serve", "--db", &db.db()])
        .args(args)
        .env("NOTES_JOB_LEASE_MS", LEASE_MS)
        .env("NOTES_STORE", db.store())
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
        store: db.store(),
    }
}

/// Where a command runs: its own store, `--db` and its kind, or a server.
enum Via {
    Local(String, &'static str),
    Served(Served),
}

impl Via {
    fn local(db: &Db) -> Via {
        Via::Local(db.db(), db.store())
    }

    /// `args` run there, and the kind of its store.
    fn args<'a>(&'a self, args: &[&'a str]) -> (Vec<&'a str>, &'static str) {
        let mut args = args.to_vec();
        let store = match self {
            Via::Local(db, store) => {
                args.extend(["--db", db]);
                store
            }
            Via::Served(served) => {
                args.extend(["--server", &served.url]);
                served.store
            }
        };
        (args, store)
    }

    /// Runs `notes` with `args` there.
    fn run(&self, args: &[&str]) -> (Value, u8) {
        let (args, store) = self.args(args);
        notes_on(store, &args)
    }

    /// Job `job` as `job show` answers it.
    fn show(&self, job: &str) -> Value {
        let (state, code) = self.run(&["job", "show", job]);
        assert_eq!(code, 0, "{state}");
        state
    }

    /// Waits until job `job`'s state passes `test`, at most [`UNTIL`].
    fn until(&self, job: &str, test: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let state = self.show(job);
            if test(&state) {
                return state;
            }
            assert!(start.elapsed() < UNTIL, "{state}");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The directory a job is given as `note import --hold`: its step `n`
/// holds, once begun, while the file `n` is in it, and writes `n.held` as
/// it holds, so a test sets the state it asserts on (a runner in its second
/// step, a first job still running) instead of betting on time. Dropped,
/// it holds no step.
struct Hold(PathBuf);

impl Hold {
    /// Holds `steps` of the job given it.
    fn steps(steps: &[u32]) -> Hold {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = scratch(&format!("hold-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        for step in steps {
            std::fs::write(dir.join(step.to_string()), "").unwrap();
        }
        Hold(dir)
    }

    /// Its `--hold`.
    fn arg(&self) -> &str {
        self.0.to_str().unwrap()
    }

    /// Waits, at most [`UNTIL`], until a runner holds in step `step`: begun,
    /// every step before it checkpointed.
    fn reached(&self, step: u32) {
        let start = Instant::now();
        while !self.0.join(format!("{step}.held")).exists() {
            assert!(start.elapsed() < UNTIL, "step {step} never held");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Lets step `step` go on.
    fn release(&self, step: u32) {
        std::fs::remove_file(self.0.join(step.to_string())).unwrap();
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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
    let (here, there) = (
        Via::local(&Db::at(&local)),
        Via::Served(served(&Db::at(&remote), &[])),
    );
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
        json!({"version": 3, "cursor": "0", "tables": {
            "changes": [],
            "job": [],
            "job_event": [],
            "job_step": [],
            "note": [
                {"id": 1, "text": "first", "done": 0},
                {"id": 2, "text": "second", "done": 0},
            ],
            "operator_audit": [],
            "operator_credential": [],
            "operator_plan": [],
            "ran": [],
            "runtime_config": [
                {"key": "runtime_config.version", "value": "1"},
                {"key": "changes.version", "value": "1"},
                {"key": "jobs.version", "value": "2"},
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
         - `POST /note/album`: Answers the name and size of each page it is given.\n\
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
    let server = served(&Db::at(&scratch("refuses").join("notes.db")), &[]);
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
    // A stream to it prints the refusal as its answer, naming the server.
    let mut printed = Vec::new();
    let request = json!({"command": "note_count"});
    let code = stream::call::<_, Refused>(&url, "/note/count", &request, io::empty(), &mut printed);
    assert_eq!(code, REFUSED);
    let refused: Refused = serde_json::from_slice(&printed).unwrap();
    assert_eq!(refused.faults[0].code, "unreachable");
    assert!(refused.error.contains(&url), "{}", refused.error);

    // A server that is not this tool's, sent a command, then a stream.
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", other.local_addr().unwrap());
    thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = other.accept().unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request).unwrap();
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
                )
                .unwrap();
        }
    });
    let request = json!({"command": "note_list"});
    let refusal = call::<_, Value>(&url, "/note/list", &request).unwrap_err();
    assert!(
        matches!(refusal, Refusal::BadAnswer { status: 200, .. }),
        "{refusal:?}"
    );
    // A stream prints what came, then the refusal as its answer, which says
    // what was read in an answer's place.
    let mut printed = Vec::new();
    let request = json!({"command": "note_count"});
    let code = stream::call::<_, Refused>(&url, "/note/count", &request, io::empty(), &mut printed);
    assert_eq!(code, REFUSED);
    let printed = String::from_utf8(printed).unwrap();
    let (came, answer) = printed.split_once('\n').unwrap();
    assert_eq!(came, "hello");
    let refused: Refused = serde_json::from_str(answer).unwrap();
    assert_eq!(refused.faults[0].code, "bad_answer");
    assert!(
        refused.error.contains("HTTP 200") && refused.error.ends_with(": hello"),
        "{}",
        refused.error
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

    let hold = Hold::steps(&[0]);
    let (state, code) = via.run(&[
        "note",
        "import",
        "2",
        "--hold",
        hold.arg(),
        "--wait",
        "--timeout",
        "0",
    ]);
    assert_eq!(code, TIMED_OUT, "{state}");
    assert_eq!(
        (&state["job"], &state["timed_out"]),
        (&json!("3"), &json!(true))
    );
    hold.release(0);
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

/// Its quick run imports the notes first, on the same store: the job's
/// import finds them, and answers their ids again.
fn a_job_waited_answers_what_its_command_answers_quick(db: &Db) {
    a_job_answers_what_its_command_answers_quick(&Via::local(db), &Via::local(db));
}

fn a_served_job_waited_answers_what_its_command_answers_quick(db: &Db) {
    let served = Via::Served(served(db, &[]));
    a_job_answers_what_its_command_answers_quick(&served, &Via::local(db));
}

/// Submits `args`, a job of `note import` whose step 1 holds, there: the
/// job, and its hold.
#[cfg(unix)]
fn held_in_its_second_step(via: &Via, args: &[&str]) -> (String, Hold) {
    let hold = Hold::steps(&[1]);
    let args = [&["note", "import"], args, &["--hold", hold.arg()]].concat();
    let (queued, _) = via.run(&args);
    (queued["job"].as_str().unwrap().to_owned(), hold)
}

/// Kills the runner of job `job` held by `hold` in its second step, its
/// first checkpointed, then waits for the job to be found lost: the runner
/// it killed, and the job lost. The step is let go once its runner is gone,
/// for the runner that resumes it.
#[cfg(unix)]
fn lose_in_its_second_step(via: &Via, job: &str, hold: &Hold) -> (Value, Value) {
    hold.reached(1);
    let state = via.show(job);
    assert_eq!(state["steps"], 1, "{state}");
    let runner = state["runner"].clone();
    assert!(
        Command::new("kill")
            .args(["-9", &runner.to_string()])
            .status()
            .unwrap()
            .success()
    );
    let lost = via.until(job, |state| state["status"] == "lost");
    hold.release(1);
    (runner, lost)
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
    let (job, hold) = held_in_its_second_step(via, &["3"]);
    let job = job.as_str();
    let (_, lost) = lose_in_its_second_step(via, job, &hold);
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

#[cfg(unix)]
fn a_killed_runner_s_job_is_lost_and_resumed(db: &Db) {
    a_killed_runner_s_job_resumes_from_its_last_checkpoint(&Via::local(db));
}

#[cfg(unix)]
fn a_killed_served_runner_s_job_is_lost_and_resumed(db: &Db) {
    a_killed_runner_s_job_resumes_from_its_last_checkpoint(&Via::Served(served(db, &[])));
}

#[cfg(unix)]
fn a_job_lost_in_a_step_that_cannot_be_repeated_fails_there(db: &Db) {
    let via = Via::local(db);
    let (job, hold) = held_in_its_second_step(&via, &["3", "--once"]);
    let job = job.as_str();
    lose_in_its_second_step(&via, job, &hold);
    let (refused, code) = via.run(&["job", "resume", job, "--wait"]);
    assert_eq!(code, REFUSED, "{refused}");
    assert_eq!(refused["faults"][0]["code"], "lost_unrepeatable");
    assert_eq!(
        refused["faults"][0]["fix"],
        "check whether that step happened, then run the command again"
    );
    assert_eq!(via.show(job)["status"], "failed");
}

#[cfg(unix)]
fn serve_resumes_its_lost_jobs_when_it_starts(db: &Db) {
    let local = Via::local(db);
    let (job, hold) = held_in_its_second_step(&local, &["2"]);
    let job = job.as_str();
    lose_in_its_second_step(&local, job, &hold);

    let server = served(db, &[]);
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
    // The first holds in its second step until the second is seen queued,
    // the second in its first until its runner is seen.
    let (hold_first, hold_second) = (Hold::steps(&[1]), Hold::steps(&[0]));
    let first = submit(&["note", "import", "2", "--hold", hold_first.arg()]);
    hold_first.reached(1);
    let runner = via.show(&first)["runner"].clone();
    let second = submit(&["note", "import", "1", "--hold", hold_second.arg()]);
    // Time for a runner that broke the cap to take it.
    thread::sleep(Duration::from_millis(100));
    assert_eq!(via.show(&second)["status"], "queued");
    assert_eq!(via.show(&first)["status"], "running");
    hold_first.release(1);

    hold_second.reached(0);
    let running = via.show(&second);
    assert_eq!(running["runner"], runner, "{running}");
    hold_second.release(0);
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

fn with_the_cap_at_one_a_second_job_waits_for_the_first(db: &Db) {
    a_second_job_waits_for_the_first(&Via::local(db), &["--jobs", "1"]);
}

fn with_a_served_cap_at_one_a_second_job_waits_for_the_first(db: &Db) {
    let served = Via::Served(served(db, &["--jobs", "1"]));
    a_second_job_waits_for_the_first(&served, &[]);
}

fn a_cap_that_is_not_a_number_above_0_is_refused(db: &Db) {
    let (refused, code) = Via::local(db).run(&["note", "import", "1", "--jobs", "0"]);
    assert_eq!(code, REFUSED);
    assert_eq!(refused["faults"][0]["code"], "bad_cap");
    assert_eq!(
        refused["faults"][0]["fix"],
        "give a whole number above 0, such as 2"
    );
}

fn a_job_cancelled_answers_job_cancelled(db: &Db) {
    let via = Via::local(db);
    // It holds in its first step until it is cancelled.
    let hold = Hold::steps(&[0]);
    let (queued, _) = via.run(&["note", "import", "3", "--hold", hold.arg()]);
    let job = queued["job"].as_str().unwrap();
    hold.reached(0);
    let (asked, code) = via.run(&["job", "cancel", job]);
    assert_eq!((&asked["changed"], code), (&json!(true), 0));
    hold.release(0);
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

/// How many jobs [`two_servers_run_each_job_once`] submits at once.
const AT_ONCE: usize = 8;

/// Two servers on one store, as servers scaled out are: jobs submitted to
/// both at once are taken by their runners as they race, and each runs
/// once, its two steps once each.
fn two_servers_run_each_job_once(db: &Db) {
    let servers = [
        Via::Served(served(db, &["--jobs", "4"])),
        Via::Served(served(db, &[])),
    ];
    let jobs: Vec<(&Via, String)> = (0..AT_ONCE)
        .map(|i| {
            let via = &servers[i % 2];
            let (queued, _) = via.run(&["note", "import", "2", "--step-ms", "50"]);
            (via, queued["job"].as_str().unwrap().to_owned())
        })
        .collect();
    for (via, job) in &jobs {
        assert_eq!(
            via.run(&["job", "wait", job]),
            (json!({"imported": [1, 2]}), 0)
        );
    }
    let ran = ran(&servers[0]);
    assert_eq!(ran.len(), 2 * AT_ONCE, "{ran:?}");
}

/// The jobs [`jobs_importing_one_note_at_once_add_it_once`] holds, and its steps, each a race.
const RACING: usize = 24;
const RACES: u32 = 5;

/// Jobs that import the same notes at the same moment, each held in each
/// step until all are and then let go together: each note is added once,
/// and every job answers their ids.
fn jobs_importing_one_note_at_once_add_it_once(db: &Db) {
    let via = Via::Served(served(db, &["--jobs", &RACING.to_string()]));
    let steps: Vec<u32> = (0..RACES).collect();
    let hold = Hold::steps(&steps);
    let count = RACES.to_string();
    let jobs: Vec<String> = (0..RACING)
        .map(|_| {
            let (queued, _) = via.run(&["note", "import", &count, "--hold", hold.arg()]);
            queued["job"].as_str().unwrap().to_owned()
        })
        .collect();
    for step in &steps {
        // A job records its step before it holds there.
        let held = RACING * (*step as usize + 1);
        let start = Instant::now();
        while ran(&via).len() < held {
            assert!(start.elapsed() < UNTIL, "not every job held in step {step}");
            thread::sleep(Duration::from_millis(20));
        }
        hold.release(*step);
    }
    let (ids, notes): (Vec<u32>, Vec<String>) = steps
        .iter()
        .map(|step| (step + 1, format!("imported {step}")))
        .unzip();
    for job in &jobs {
        assert_eq!(
            via.run(&["job", "wait", job]),
            (json!({ "imported": ids }), 0)
        );
    }
    assert_eq!(via.run(&["note", "list"]).0, json!({ "notes": notes }));
}

/// A runner of one server killed mid-job: once its lease passes, the next
/// runner of the other server to take a job takes it too, and runs it on
/// from its checkpoint, step 0 not run again.
#[cfg(unix)]
fn another_server_s_runner_takes_a_killed_runner_s_job(db: &Db) {
    let (a, b) = (Via::Served(served(db, &[])), Via::Served(served(db, &[])));
    let (job, hold) = held_in_its_second_step(&a, &["3"]);
    let job = job.as_str();
    let (killed, _) = lose_in_its_second_step(&a, job, &hold);

    // The other server's runner takes the job it was started for, then the
    // lost one.
    let (other, code) = b.run(&["note", "import", "1", "--wait"]);
    assert_eq!((other, code), (json!({"imported": [1]}), 0));
    let taken = b.until(job, |state| state["status"] != "lost");
    assert_ne!(taken["runner"], killed, "{taken}");
    assert_eq!(
        b.run(&["job", "wait", job]),
        (json!({"imported": [1, 2, 3]}), 0)
    );
    // Its step 0, and 1 it was killed in; then the other
    // job's 0, and its own 1 and 2: its step 0 not run again.
    let ran = ran(&a);
    let count = |step: i64| ran.iter().filter(|ran| **ran == json!(step)).count();
    assert_eq!((count(0), count(2)), (2, 1), "{ran:?}");
    assert!(ran.ends_with(&[0, 1, 2].map(|step| json!(step))), "{ran:?}");
}

on_each_store! {
    ready_only_while_its_store_answers,
    a_job_waited_answers_what_its_command_answers_quick,
    a_served_job_waited_answers_what_its_command_answers_quick,
    #[cfg(unix)]
    a_killed_runner_s_job_is_lost_and_resumed,
    #[cfg(unix)]
    a_killed_served_runner_s_job_is_lost_and_resumed,
    #[cfg(unix)]
    a_job_lost_in_a_step_that_cannot_be_repeated_fails_there,
    #[cfg(unix)]
    serve_resumes_its_lost_jobs_when_it_starts,
    with_the_cap_at_one_a_second_job_waits_for_the_first,
    with_a_served_cap_at_one_a_second_job_waits_for_the_first,
    a_cap_that_is_not_a_number_above_0_is_refused,
    a_job_cancelled_answers_job_cancelled,
    a_job_followed_prints_its_events_then_its_answer,
    two_servers_run_each_job_once,
    jobs_importing_one_note_at_once_add_it_once,
    #[cfg(unix)]
    another_server_s_runner_takes_a_killed_runner_s_job,
}

/// Runs `notes` with `args` there, `input` its stdin: all it printed, and
/// its exit code.
fn streamed(via: &Via, args: &[&str], input: &[u8]) -> (String, u8) {
    let (args, store) = via.args(args);
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(&args)
        .env("NOTES_STORE", store)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // A stream that answers before it reads all of its stdin ends without
    // it: the rest finds the pipe closed.
    let _ = child.stdin.take().unwrap().write_all(input);
    let output = child.wait_with_output().unwrap();
    let code = u8::try_from(output.status.code().unwrap()).unwrap();
    (String::from_utf8(output.stdout).unwrap(), code)
}

#[test]
fn a_stream_prints_the_same_bytes_here_and_served() {
    let dir = scratch("stream");
    let here = Via::local(&Db::at(&dir.join("local").join("notes.db")));
    let there = Via::Served(served(&Db::at(&dir.join("remote").join("notes.db")), &[]));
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
}

/// `job follow` streams the job's events from the store as they are kept,
/// then its answer, the same bytes here and served.
fn a_job_followed_prints_its_events_then_its_answer(db: &Db) {
    let (here, there) = (Via::local(db), Via::Served(served(db, &[])));
    let both = |args: &[&str]| {
        let (here, there) = (streamed(&here, args, b""), streamed(&there, args, b""));
        assert_eq!(here, there, "{args:?}");
        here
    };
    here.run(&["note", "import", "2", "--step-ms", "200"]);
    assert_eq!(
        both(&["job", "follow", "1"]),
        (
            "{\"event\":{\"imported\":1}}\n{\"event\":{\"imported\":2}}\n{\"imported\":[1,2]}\n"
                .to_owned(),
            0
        )
    );
    let (refused, code) = both(&["job", "follow", "9"]);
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
        Via::Local(db, _) => (vec![], ["--db", db]),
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
        Via::local(&Db::at(&dir.join("notes.db"))),
        Via::Served(served(&Db::at(&dir.join("served.db")), &[])),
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
    let served = Via::Served(served(&Db::at(&dir.join("served.db")), &[]));
    for via in [Via::local(&Db::at(&dir.join("notes.db"))), served] {
        let mut args = vec!["note", "count", "--every", "1"];
        match &via {
            Via::Local(db, _) => args.extend(["--db", db]),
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
    let here = Via::local(&Db::at(&dir.join("notes.db")));
    assert_eq!(here.run(&["note", "attach", "--photo", photo]), expected);
    let server = served(&Db::at(&dir.join("served.db")), &[]);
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
    let here = Via::local(&Db::at(&dir.join("notes.db")));
    let (answer, code) = here.run(&["note", "attach", "--photo", photo]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "too_large", "{answer}");
    let client = Via::Served(served(&Db::at(&dir.join("served.db")), &[]));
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
    let server = served(&Db::at(&scratch("upload").join("served.db")), &[]);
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

/// `notes`'s bound of `note album`'s pages together, `ALBUM_MAX`.
const ALBUM_MAX: usize = PHOTO_MAX * 3 / 2;

#[test]
fn a_body_s_files_are_bounded_together_apart_from_each_file_s_limit() {
    let dir = scratch("album");
    std::fs::create_dir_all(&dir).unwrap();
    let page = |name: &str, len: usize| {
        let path = dir.join(name);
        std::fs::write(&path, vec![1; len]).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let server = served(&Db::at(&dir.join("served.db")), &[]);
    let url = server.url.clone();
    let client = Via::Served(server);

    // Three pages, each within a file's limit and together within the
    // bound, are taken.
    let each = ALBUM_MAX / 3;
    let (a, b, c) = (page("a", each), page("b", each), page("c", each));
    let (answer, code) = client.run(&["note", "album", "--page", &a, "--page", &b, "--page", &c]);
    let pages: Vec<Value> = ["a", "b", "c"]
        .iter()
        .map(|name| json!({"name": name, "bytes": each}))
        .collect();
    assert_eq!((answer, code), (json!({ "pages": pages }), 0));

    // Two pages, each within a file's limit, together past the bound, are
    // refused: the second as soon as the server has read past the bound.
    let (one, two) = (page("one", PHOTO_MAX), page("two", PHOTO_MAX));
    let (answer, code) = client.run(&["note", "album", "--page", &one, "--page", &two]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "too_large", "{answer}");
    assert_eq!(
        answer["faults"][0]["message"],
        format!("the sum of the body's files is larger than the {ALBUM_MAX} bytes it may be")
    );

    // A length past the bound, though within the files' limits one by
    // one, is refused before a byte of the body is read.
    let multipart = "Content-Type: multipart/form-data; boundary=b\r\n";
    let head = format!("{multipart}Content-Length: {}\r\n", 3 * PHOTO_MAX);
    let (status, answer, _) = post_raw(&url, "/note/album", &head, |_| 0);
    assert_eq!(status, 413, "{answer}");

    // A chunked body is read no further than the request's JSON and the
    // bound: the first page whole, the second until the bound, never the
    // [`stream_mib`] MiB sent after it.
    let mib = stream_mib();
    let head = format!("{multipart}Transfer-Encoding: chunked\r\n");
    let (status, answer, sent) = post_raw(&url, "/note/album", &head, move |out| {
        let chunk =
            |bytes: &[u8]| [format!("{:x}\r\n", bytes.len()).as_bytes(), bytes, b"\r\n"].concat();
        let json = r#"{"command":"note_album","page":["page","page"]}"#;
        let part = |name| {
            format!(
                "--b\r\nContent-Disposition: form-data; name=\"page\"; filename=\"{name}\"\r\n\r\n"
            )
        };
        let mut first = format!(
            "--b\r\nContent-Disposition: form-data; name=\"request\"\r\n\r\n{json}\r\n{}",
            part("one")
        )
        .into_bytes();
        first.extend(vec![0; PHOTO_MAX]);
        first.extend(format!("\r\n{}", part("two")).into_bytes());
        let mut sent = 0;
        if out.write_all(&chunk(&first)).is_err() {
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
    assert_eq!(status, 413, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "too_large");
    assert!(sent < mib << 20, "the whole body went out: {sent}");
}

/// What `GET path` of the server at `url` answers: its status and body.
fn get(url: &str, path: &str) -> (u16, Value) {
    let mut response = ureq::get(format!("{url}{path}"))
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap();
    let body = response.body_mut().read_to_string().unwrap();
    (
        response.status().as_u16(),
        serde_json::from_str(&body).unwrap(),
    )
}

/// `/readyz` is ready while the store answers, and `/healthz` live
/// whatever the store does.
fn ready_only_while_its_store_answers(db: &Db) {
    let server = served(db, &[]);
    let live = (200, json!({"live": true}));
    assert_eq!(get(&server.url, "/healthz"), live);
    assert_eq!(get(&server.url, "/readyz"), (200, json!({"ready": true})));
    db.break_down();
    let (status, body) = get(&server.url, "/readyz");
    assert_eq!(
        (status, &body["faults"][0]["code"]),
        (503, &json!("not_ready")),
        "{body}"
    );
    assert_eq!(get(&server.url, "/healthz"), live);
}

#[cfg(unix)]
/// Waits, at most `within`, until the served copy ends: its exit status
/// and how long it took.
fn ended(server: &mut Served, within: Duration) -> (std::process::ExitStatus, Duration) {
    let start = Instant::now();
    loop {
        if let Some(status) = server.child.try_wait().unwrap() {
            return (status, start.elapsed());
        }
        assert!(start.elapsed() < within, "it did not end in {within:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
/// Runs `note import 1 --quick` on the served copy, held in its step 0 by
/// `hold`, on a thread of its own: what it answers.
fn import_held(server: &Served, hold: &Hold) -> thread::JoinHandle<(Value, u8)> {
    let (url, hold) = (server.url.clone(), hold.arg().to_owned());
    let import = [
        "note", "import", "1", "--quick", "--hold", &hold, "--server", &url,
    ]
    .map(str::to_owned);
    thread::spawn(move || notes(&import.each_ref().map(String::as_str)))
}

#[cfg(unix)]
#[test]
fn sent_sigterm_a_server_answers_what_it_is_answering_refuses_the_next_and_ends() {
    let mut server = served(&Db::at(&scratch("drain").join("notes.db")), &[]);
    let hold = Hold::steps(&[0]);
    let import = import_held(&server, &hold);
    hold.reached(0);
    assert!(stop::terminate(&server.child));
    let address = server.url.trim_start_matches("http://").to_owned();
    let start = Instant::now();
    while std::net::TcpStream::connect(&address).is_ok() {
        assert!(start.elapsed() < UNTIL, "it still takes new connections");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        server.child.try_wait().unwrap().is_none(),
        "it ended before it answered its request"
    );
    hold.release(0);
    assert_eq!(import.join().unwrap(), (json!({"imported": [1]}), 0));
    let (status, _) = ended(&mut server, UNTIL);
    assert!(status.success(), "{status}");
}

#[cfg(unix)]
#[test]
fn sent_sigterm_a_server_ends_within_its_drain_bound_a_request_that_does_not() {
    let db = Db::at(&scratch("bound").join("notes.db"));
    let mut server = served(&db, &["--drain-ms", "300"]);
    let hold = Hold::steps(&[0]);
    let import = import_held(&server, &hold);
    hold.reached(0);
    assert!(stop::terminate(&server.child));
    let (status, took) = ended(&mut server, UNTIL);
    assert!(status.success(), "{status}");
    assert!(took >= Duration::from_millis(300), "it ended in {took:?}");
    assert!(took < Duration::from_secs(10), "it ended in {took:?}");
    let (answer, code) = import.join().unwrap();
    assert_eq!(
        (&answer["faults"][0]["code"], code),
        (&json!("unreachable"), REFUSED),
        "{answer}"
    );
}

/// A stream that answers before it reads its stdin, a `job follow` of a
/// job there is not, while its client still sends stdin: the client reads
/// the whole answer every time, however much of its stdin the server
/// never read. A server that ends the connection with stdin unread in it
/// resets it, and the client can lose the answer it had not read yet.
#[test]
fn a_stream_answers_its_client_while_the_client_still_sends() {
    let dir = scratch("unread");
    let there = Via::Served(served(&Db::at(&dir.join("served.db")), &[]));
    let input = [&[b'a'; 63][..], b"\n"].concat().repeat(4 * 1024);
    for round in 0..20 {
        let (printed, code) = streamed(&there, &["job", "follow", "9"], &input);
        let answer: Value = serde_json::from_str(&printed)
            .unwrap_or_else(|error| panic!("round {round}: {error}: {printed}"));
        assert_eq!(
            (answer["faults"][0]["code"].as_str(), code),
            (Some("no_such_job"), REFUSED),
            "round {round}: {printed}"
        );
    }
}

/// A stream whose client's stdin never ends, a terminal's, still ends once
/// its command has answered: the server does not wait for the rest of it.
#[test]
fn a_stream_whose_stdin_never_ends_ends_once_answered() {
    let dir = scratch("endless");
    let there = Via::Served(served(&Db::at(&dir.join("served.db")), &[]));
    let (args, store) = there.args(&["job", "follow", "9"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(&args)
        .env("NOTES_STORE", store)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Held open, never written, never closed: a terminal no one types at.
    let _stdin = child.stdin.take().unwrap();
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "still running");
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(i32::from(REFUSED)));
    let mut printed = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut printed)
        .unwrap();
    let answer: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(answer["faults"][0]["code"], "no_such_job");
    // The server goes on answering.
    assert_eq!(there.run(&["note", "list"]), (json!({"notes": []}), 0));
}

/// A job queued answers itself as it was queued, `queued`, however soon the
/// server's runner takes it and ends it.
#[test]
fn a_job_queued_answers_queued_however_soon_it_ends() {
    let dir = scratch("queued");
    let there = Via::Served(served(&Db::at(&dir.join("served.db")), &[]));
    for round in 0..30 {
        let (queued, code) = there.run(&["note", "import", "1"]);
        assert_eq!(
            (queued["status"].as_str(), code),
            (Some("queued"), 0),
            "round {round}: {queued}"
        );
        assert_eq!(queued["started"], Value::Null, "round {round}: {queued}");
    }
}

#[test]
fn a_stream_carries_its_headers_and_none_that_would_break_its_head() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let head = thread::spawn(move || {
        let (stream, _) = server.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut head = String::new();
        while reader.read_line(&mut head).unwrap() > 2 {}
        (&stream)
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        head
    });
    let headers = [
        ("Authorization", "Bearer op_1"),
        ("X-Smuggled", "a\r\nX-Injected: b"),
    ];
    let request = json!({"command": "note_count"});
    stream::call_with::<_, Refused>(
        &url,
        "/note/count",
        &request,
        &headers,
        io::empty(),
        &mut Vec::new(),
    );
    let head = head.join().unwrap();
    assert!(
        head.contains("\r\nAuthorization: Bearer op_1\r\n"),
        "{head}"
    );
    assert!(
        !head.contains("X-Smuggled") && !head.contains("X-Injected"),
        "{head}"
    );
}
