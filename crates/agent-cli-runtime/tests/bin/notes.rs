//! `notes`, a tiny tool wired to agent-cli-runtime as a tool with `db`,
//! `serve` and `jobs` is: clap parses a `Request`, `handle` answers it from
//! the store, and the binary carries the two in-process or, with `--server`,
//! over HTTP to a served copy. `note import` is a job; `tests/tool.rs` runs
//! the binary.

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::Duration,
};

use agent_cli_runtime::{
    Outcome, Refusal, Refused,
    db::Store,
    jobs::{JobCommand, Jobs, Reply, Steps, Wait, follow},
    serve::{Api, Server, call},
};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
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
    /// How many jobs may run at once.
    #[arg(long, global = true)]
    jobs: Option<String>,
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
    /// Works with jobs.
    #[command(subcommand)]
    Job(JobCommand),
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
    /// Imports notes, one step each: a job.
    #[command(verbatim_doc_comment)]
    Import {
        count: u32,
        /// How long each step takes.
        #[arg(long, default_value_t = 0)]
        step_ms: u64,
        /// Takes each step as one that cannot be repeated.
        #[arg(long)]
        once: bool,
        /// Runs it as a quick command, in this process.
        #[arg(long)]
        quick: bool,
        #[command(flatten)]
        wait: Wait,
    },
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
    NoteAdd {
        text: String,
    },
    NoteList,
    NoteImport {
        count: u32,
        step_ms: u64,
        once: bool,
        quick: bool,
        wait: Wait,
    },
    DbExport,
    Job(JobCommand),
}

/// What a command answers.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Answer {
    Refused(Refused),
    Job(Reply),
    Done(Value),
}

impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        match self {
            Answer::Refused(refused) => refused.exit_code(),
            Answer::Job(reply) => reply.exit_code(),
            Answer::Done(_) => 0,
        }
    }

    fn http_status(&self) -> u16 {
        match self {
            Answer::Refused(refused) => refused.http_status(),
            Answer::Job(reply) => reply.http_status(),
            Answer::Done(_) => 200,
        }
    }
}

impl From<Refused> for Answer {
    fn from(refused: Refused) -> Answer {
        Answer::Refused(refused)
    }
}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Answer {
        Answer::Job(reply)
    }
}

impl From<Refusal> for Answer {
    fn from(refusal: Refusal) -> Answer {
        Answer::Refused(refusal.into())
    }
}

/// The store's schema, in its steps.
const STEPS: &[&str] = &[
    "CREATE TABLE note (id INTEGER PRIMARY KEY, text TEXT NOT NULL)",
    "ALTER TABLE note ADD COLUMN done INTEGER NOT NULL DEFAULT 0",
    "CREATE TABLE ran (step INTEGER NOT NULL)",
];

/// The one function every command runs through.
fn handle(db: Option<&Path>, cap: Option<&str>, request: Request) -> Answer {
    let jobs = || Jobs::new("notes", db, STEPS, cap);
    match request {
        Request::NoteImport {
            quick: false, wait, ..
        } => match jobs() {
            Ok(jobs) => jobs.submit("/note/import", &request, wait),
            Err(refusal) => refusal.into(),
        },
        Request::Job(command) => match jobs() {
            Ok(jobs) => jobs.answer(command, |steps, request| work(db, steps, request)),
            Err(refusal) => refusal.into(),
        },
        request => work(db, &mut Steps::here(), request),
    }
}

/// Does a command, its steps in `steps`.
fn work(db: Option<&Path>, steps: &mut Steps, request: Request) -> Answer {
    match answer(db, steps, request) {
        Ok(json) => Answer::Done(json),
        Err(refusal) => refusal.into(),
    }
}

fn failed(error: rusqlite::Error) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}

fn answer(db: Option<&Path>, steps: &mut Steps, request: Request) -> Result<Value, Refusal> {
    let mut store = Store::open("notes", db, STEPS)?;
    let connection = store.connection();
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
        Request::NoteImport {
            count,
            step_ms,
            once,
            ..
        } => {
            drop(store);
            let mut ids = Vec::new();
            for step in 0..count {
                let run = || import(db, step, step_ms);
                ids.push(if once {
                    steps.once(run)?
                } else {
                    steps.step(run)?
                });
            }
            json!({ "imported": ids })
        }
        Request::DbExport => store.export()?,
        Request::Job(_) => unreachable!("handle answers a job command"),
    })
}

/// Imports note `step`, idempotently: it records that it ran, takes
/// `step_ms`, and answers the note's id.
fn import(db: Option<&Path>, step: u32, step_ms: u64) -> Result<i64, Refusal> {
    let mut store = Store::open("notes", db, STEPS)?;
    let connection = store.connection();
    connection
        .execute("INSERT INTO ran (step) VALUES (?1)", [step])
        .map_err(failed)?;
    thread::sleep(Duration::from_millis(step_ms));
    let text = format!("imported {step}");
    connection
        .execute(
            "INSERT INTO note (text) SELECT ?1 WHERE NOT EXISTS (SELECT 1 FROM note WHERE text = ?1)",
            [&text],
        )
        .map_err(failed)?;
    connection
        .query_row("SELECT id FROM note WHERE text = ?1", [&text], |row| {
            row.get(0)
        })
        .map_err(failed)
}

fn api() -> Api {
    Api::new(&Cli::command(), &["help", "serve", "job/run", "job/follow"])
}

fn print(answer: &impl Serialize) {
    let mut stdout = std::io::stdout();
    let _ = writeln!(
        stdout,
        "{}",
        serde_json::to_string(answer).unwrap_or_default()
    );
    let _ = stdout.flush();
}

fn main() -> ExitCode {
    let mut command = Cli::command();
    let matches = command
        .try_get_matches_from_mut(std::env::args_os())
        .unwrap_or_else(|error| error.exit());
    let path = Api::path(&matches);
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    let (db, cap) = (cli.db.as_deref(), cli.jobs.as_deref());
    let transport = |path: &str, request: Request| match &cli.server {
        Some(server) => call(server, path, &request).unwrap_or_else(Answer::from),
        None => handle(db, cap, request),
    };
    let answer = match cli.command {
        Command::Note(NoteCommand::Add { text }) => transport(&path, Request::NoteAdd { text }),
        Command::Note(NoteCommand::List) => transport(&path, Request::NoteList),
        Command::Note(NoteCommand::Import {
            count,
            step_ms,
            once,
            quick,
            wait,
        }) => transport(
            &path,
            Request::NoteImport {
                count,
                step_ms,
                once,
                quick,
                wait,
            },
        ),
        Command::Db(DbCommand::Export) => transport(&path, Request::DbExport),
        Command::Job(command @ JobCommand::Run { .. }) => handle(db, cap, Request::Job(command)),
        Command::Job(JobCommand::Follow { job }) => follow(
            &job,
            |path, command| transport(path, Request::Job(command)),
            |event| print(&event),
        ),
        Command::Job(command) => transport(&path, Request::Job(command)),
        Command::Help { topic } => {
            assert_eq!(topic, "api");
            print!("{}", api().markdown());
            return ExitCode::SUCCESS;
        }
        Command::Serve { listen } => {
            let server = match Server::bind(&listen) {
                Ok(server) => server,
                Err(refusal) => {
                    let answer = Answer::from(refusal);
                    print(&answer);
                    return ExitCode::from(answer.exit_code());
                }
            };
            let resumed = Jobs::new("notes", db, STEPS, cap).and_then(|jobs| jobs.resume_lost());
            match resumed {
                Ok(resumed) => print(&json!({
                    "serving": format!("http://{}", server.address()),
                    "resumed": resumed,
                })),
                Err(refusal) => {
                    let answer = Answer::from(refusal);
                    print(&answer);
                    return ExitCode::from(answer.exit_code());
                }
            }
            let (db, cap) = (cli.db.clone(), cli.jobs.clone());
            server.run(&api(), move |request| {
                handle(db.as_deref(), cap.as_deref(), request)
            });
            return ExitCode::SUCCESS;
        }
    };
    print(&answer);
    ExitCode::from(answer.exit_code())
}
