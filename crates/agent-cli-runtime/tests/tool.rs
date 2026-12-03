//! `notes`, a tiny tool wired to agent-cli-runtime as a tool with `db` and
//! `serve` is: clap parses a `Request`, `handle` answers it from the store,
//! and the binary carries the two in-process or, with `--server`, over HTTP
//! to a served copy. Every command run both ways answers the same JSON and
//! exit code.

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
};

use agent_cli_runtime::{
    Outcome, REFUSED, Refusal, Refused,
    db::Store,
    serve::{Api, Server, call},
};
use clap::{CommandFactory, Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Keeps notes.
#[derive(Parser)]
#[command(name = "notes", disable_help_subcommand = true)]
struct Cli {
    /// Where the store is.
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    /// The server to run the command on, instead of in this process.
    #[arg(long, global = true)]
    server: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Works with notes.
    #[command(subcommand)]
    Note(NoteCommand),
    /// Works with the store.
    #[command(subcommand)]
    Db(DbCommand),
    /// Shows a topic; `help api` lists the HTTP API.
    Help { topic: String },
    /// Serves the notes.
    Serve {
        #[arg(long, default_value = "127.0.0.1:0")]
        listen: String,
    },
}

#[derive(Subcommand)]
enum NoteCommand {
    /// Adds a note.
    ///
    /// Answers its id.
    #[command(verbatim_doc_comment)]
    Add { text: String },
    /// Lists every note.
    #[command(verbatim_doc_comment)]
    List,
}

#[derive(Subcommand)]
enum DbCommand {
    /// Answers the whole store as JSON.
    #[command(verbatim_doc_comment)]
    Export,
}

/// A command as data: what `handle` answers.
#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Request {
    NoteAdd { text: String },
    NoteList,
    DbExport,
}

/// What a command answers.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Answer {
    Refused(Refused),
    Done(Value),
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        match self {
            Answer::Refused(refused) => refused.exit_code(),
            Answer::Done(_) => 0,
        }
    }

    fn http_status(&self) -> u16 {
        match self {
            Answer::Refused(refused) => refused.http_status(),
            Answer::Done(_) => 200,
        }
    }
}

/// The store's schema, in its steps.
const STEPS: &[&str] = &[
    "CREATE TABLE note (id INTEGER PRIMARY KEY, text TEXT NOT NULL)",
    "ALTER TABLE note ADD COLUMN done INTEGER NOT NULL DEFAULT 0",
];

/// The one function every command runs through.
fn handle(db: Option<&Path>, request: Request) -> Answer {
    match answer(db, request) {
        Ok(json) => Answer::Done(json),
        Err(refusal) => Answer::Refused(refusal.into()),
    }
}

fn answer(db: Option<&Path>, request: Request) -> Result<Value, Refusal> {
    let mut store = Store::open("notes", db, STEPS)?;
    let connection = store.connection();
    let failed = |error: rusqlite::Error| Refusal::Store {
        message: error.to_string(),
    };
    Ok(match request {
        Request::NoteAdd { text } => {
            connection
                .execute("INSERT INTO note (text) VALUES (?1)", [&text])
                .map_err(failed)?;
            json!({ "id": connection.last_insert_rowid(), "changed": true })
        }
        Request::NoteList => {
            let mut statement = connection
                .prepare("SELECT text FROM note ORDER BY id")
                .map_err(failed)?;
            let notes = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            json!({ "notes": notes })
        }
        Request::DbExport => store.export()?,
    })
}

/// Runs `notes` with `args`: its answer, as it would print it, and its exit
/// code. `serve` answers what it refused, or serves on a thread of its own
/// and answers where.
fn run(args: &[&str]) -> (Value, u8) {
    let mut command = Cli::command();
    let matches = command.try_get_matches_from_mut(args).unwrap();
    let path = Api::path(&matches);
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches(&matches).unwrap();
    let request = match cli.command {
        Command::Note(NoteCommand::Add { text }) => Request::NoteAdd { text },
        Command::Note(NoteCommand::List) => Request::NoteList,
        Command::Db(DbCommand::Export) => Request::DbExport,
        Command::Help { topic } => {
            assert_eq!(topic, "api");
            return (Value::from(api().markdown()), 0);
        }
        Command::Serve { listen } => {
            let answer = match Server::bind(&listen) {
                Ok(server) => {
                    let address = server.address();
                    let db = cli.db;
                    thread::spawn(move || {
                        server.run(&api(), move |request| handle(db.as_deref(), request))
                    });
                    Answer::Done(json!({ "serving": format!("http://{address}") }))
                }
                Err(refusal) => Answer::Refused(refusal.into()),
            };
            return printed(&answer);
        }
    };
    let answer = match cli.server {
        Some(server) => {
            call(&server, &path, &request).unwrap_or_else(|refusal| Answer::Refused(refusal.into()))
        }
        None => handle(cli.db.as_deref(), request),
    };
    printed(&answer)
}

fn printed(answer: &Answer) -> (Value, u8) {
    (serde_json::to_value(answer).unwrap(), answer.exit_code())
}

fn api() -> Api {
    Api::new(&Cli::command(), &["help", "serve"])
}

/// A served copy of `notes` on its own store: its URL.
fn served(db: &Path) -> String {
    let (answer, code) = run(&["notes", "serve", "--db", db.to_str().unwrap()]);
    assert_eq!(code, 0, "{answer}");
    answer["serving"].as_str().unwrap().to_owned()
}

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "agent-cli-runtime-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn in_process_and_served_answer_the_same() {
    let dir = scratch();
    let local = dir.join("local").join("notes.db");
    let local = local.to_str().unwrap();
    let remote = dir.join("remote").join("notes.db");
    let server = served(&remote);
    let both = |args: &[&str]| {
        let mut here = vec!["notes"];
        here.extend_from_slice(args);
        let mut there = here.clone();
        here.extend(["--db", local]);
        there.extend(["--server", &server]);
        let (here, there) = (run(&here), run(&there));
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
        json!({"version": 2, "tables": {"note": [
            {"id": 1, "text": "first", "done": 0},
            {"id": 2, "text": "second", "done": 0},
        ]}})
    );

    // A newer binary wrote both stores: each refuses alike, and is not written.
    for db in [Path::new(local), &remote] {
        let connection = rusqlite::Connection::open(db).unwrap();
        connection.pragma_update(None, "user_version", 3).unwrap();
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
        run(&["notes", "help", "api"]).0,
        "- `POST /note/add`: Adds a note.\n\
         - `POST /note/list`: Lists every note.\n\
         - `POST /db/export`: Answers the whole store as JSON.\n"
    );
}

#[test]
fn serve_refuses_an_address_that_is_not_loopback() {
    let (answer, code) = run(&["notes", "serve", "--listen", "0.0.0.0:7878"]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "not_loopback");
    let (answer, _) = run(&["notes", "serve", "--listen", "localhost"]);
    assert_eq!(answer["faults"][0]["code"], "bad_listen");
}

#[test]
fn serve_refuses_a_port_another_process_holds() {
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let listen = held.local_addr().unwrap().to_string();
    let (answer, code) = run(&["notes", "serve", "--listen", &listen]);
    assert_eq!(code, REFUSED);
    assert_eq!(answer["faults"][0]["code"], "listen_failed");
}

#[test]
fn a_server_refuses_what_is_not_a_command_with_its_status() {
    let dir = scratch();
    let server = served(&dir.join("notes.db"));
    let post = |path: &str, body: &str| {
        let mut response = ureq::post(format!("{server}{path}"))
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
    assert_eq!(post("/note/list", "not json"), (400, json!("bad_request")));
    let mut get = ureq::get(format!("{server}/note/list"))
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
    let (answer, code) = run(&["notes", "note", "list", "--server", &url]);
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
    let refusal = call::<_, Value>(&url, "/note/list", &Request::NoteList).unwrap_err();
    assert!(
        matches!(refusal, Refusal::BadAnswer { status: 200, .. }),
        "{refusal:?}"
    );
}
