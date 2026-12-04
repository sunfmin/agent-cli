//! `notes`, a tiny tool wired to agent-cli-runtime as a tool with `db`,
//! `serve`, `jobs` and `stream` is: clap parses a `Request`, `handle`
//! answers it from the store, and the binary carries the two in-process or,
//! with `--server`, over HTTP to a served copy. `note import` is a job,
//! `note count` and `job follow` are streams, `note attach` takes a file;
//! `tests/tool.rs` runs the binary.

use std::{
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::Duration,
};

use agent_cli_runtime::{
    File, Outcome, Refusal, Refused,
    db::Store,
    file::FileArg,
    jobs::{JobCommand, Jobs, Reply, Steps, Wait},
    serve::{Api, Server, call},
    stream::{self, Events},
};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Keeps notes.
#[derive(Parser)]
#[command(name = "notes", version, disable_help_subcommand = true)]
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
    /// Shows a topic; `help api` lists the HTTP API, `help openapi` answers it
    /// as an OpenAPI document.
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
    /// Answers the file it is given, its bytes in hex.
    #[command(verbatim_doc_comment)]
    Attach {
        /// The file, at most 1 MiB.
        #[arg(long)]
        photo: FileArg,
    },
    /// Counts the lines and bytes of stdin: a stream.
    ///
    /// Emits `{"lines": <n>}` each `--every` lines, then answers the
    /// totals. It reads the caller's stdin, through the request's body when
    /// served.
    #[command(verbatim_doc_comment)]
    Count {
        /// Emits an event each this many lines; 0 emits none.
        #[arg(long, default_value_t = 0)]
        every: u64,
    },
}

#[derive(Subcommand)]
enum DbCommand {
    /// Answers the whole store as JSON.
    #[command(verbatim_doc_comment)]
    Export,
}

/// A command as data: what `handle` answers.
#[derive(Serialize, Deserialize, JsonSchema)]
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
    NoteCount {
        every: u64,
    },
    NoteAttach {
        photo: File,
    },
    DbExport,
    Job(JobCommand),
}

/// What a command answers.
#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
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

/// The most bytes a file may be, read here or served.
const PHOTO_MAX: u64 = 1024 * 1024;

/// The store's schema, in its steps.
const STEPS: &[&str] = &[
    "CREATE TABLE note (id INTEGER PRIMARY KEY, text TEXT NOT NULL)",
    "ALTER TABLE note ADD COLUMN done INTEGER NOT NULL DEFAULT 0",
    "CREATE TABLE ran (step INTEGER NOT NULL)",
];

/// The one function every command runs through: a stream reads `input`
/// and emits on `events`, the others neither.
fn handle(
    db: Option<&Path>,
    cap: Option<&str>,
    request: Request,
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
    let jobs = || Jobs::new("notes", db, STEPS, cap);
    match request {
        Request::NoteCount { every } => match count(input, events, every) {
            Ok(json) => Answer::Done(json),
            Err(refusal) => refusal.into(),
        },
        Request::Job(JobCommand::Follow { job }) => match jobs() {
            Ok(jobs) => jobs.follow(&job, events),
            Err(refusal) => refusal.into(),
        },
        Request::NoteImport {
            quick: false, wait, ..
        } => match jobs() {
            Ok(jobs) => jobs.submit("/note/import", &request, wait),
            Err(refusal) => refusal.into(),
        },
        Request::Job(command) => match jobs() {
            Ok(jobs) => jobs.answer(command, |steps, events, request| {
                work(db, steps, events, request)
            }),
            Err(refusal) => refusal.into(),
        },
        request => work(db, &mut Steps::here(), events, request),
    }
}

/// Counts the lines and bytes of `input`, a chunk at a time, emitting the
/// lines so far each `every` lines.
fn count(input: &mut dyn BufRead, events: &mut Events<'_>, every: u64) -> Result<Value, Refusal> {
    let (mut lines, mut bytes) = (0u64, 0u64);
    loop {
        let chunk = input.fill_buf().map_err(|error| Refusal::BadRequest {
            message: error.to_string(),
        })?;
        if chunk.is_empty() {
            return Ok(json!({ "lines": lines, "bytes": bytes }));
        }
        let read = chunk.len();
        for _ in chunk.iter().filter(|&&byte| byte == b'\n') {
            lines += 1;
            if every > 0 && lines % every == 0 {
                events.emit(&json!({ "lines": lines }))?;
            }
        }
        input.consume(read);
        bytes += read as u64;
    }
}

/// Does a command, its steps in `steps`, its events on `events`.
fn work(db: Option<&Path>, steps: &mut Steps, events: &mut Events<'_>, request: Request) -> Answer {
    match answer(db, steps, events, request) {
        Ok(json) => Answer::Done(json),
        Err(refusal) => refusal.into(),
    }
}

fn failed(error: rusqlite::Error) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}

fn answer(
    db: Option<&Path>,
    steps: &mut Steps,
    events: &mut Events<'_>,
    request: Request,
) -> Result<Value, Refusal> {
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
                // Emitted inside the step: a resumed job does not emit it again.
                let mut run = || {
                    let id = import(db, step, step_ms)?;
                    events.emit(&json!({ "imported": id }))?;
                    Ok(id)
                };
                ids.push(if once {
                    steps.once(&mut run)?
                } else {
                    steps.step(&mut run)?
                });
            }
            json!({ "imported": ids })
        }
        Request::DbExport => store.export()?,
        Request::NoteAttach { photo } => {
            let hex: String = photo.bytes.iter().map(|b| format!("{b:02x}")).collect();
            json!({
                "part": photo.part,
                "name": photo.name,
                "content_type": photo.content_type,
                "bytes": hex,
            })
        }
        Request::NoteCount { .. } | Request::Job(_) => {
            unreachable!("handle answers a stream and a job command")
        }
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
    Api::new(&Cli::command(), &["help", "serve", "job/run"])
        .streams(&["/note/count", "/job/follow"])
        .files_up_to(PHOTO_MAX)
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
        None => handle(
            db,
            cap,
            request,
            &mut io::empty(),
            &mut Events::to(&mut io::sink()),
        ),
    };
    // A stream prints its own lines and answers its exit code.
    let streamed = |path: &str, request: Request| {
        let code = match &cli.server {
            Some(server) => {
                stream::call::<_, Answer>(server, path, &request, io::stdin(), &mut io::stdout())
            }
            None => stream::here(
                &mut io::stdin().lock(),
                &mut io::stdout(),
                |input, events| handle(db, cap, request, input, events),
            ),
        };
        ExitCode::from(code)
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
        Command::Note(NoteCommand::Count { every }) => {
            return streamed(&path, Request::NoteCount { every });
        }
        Command::Note(NoteCommand::Attach { photo }) => match photo.read(PHOTO_MAX) {
            Ok(photo) => transport(&path, Request::NoteAttach { photo }),
            Err(refusal) => refusal.into(),
        },
        Command::Db(DbCommand::Export) => transport(&path, Request::DbExport),
        Command::Job(command @ JobCommand::Run { .. }) => handle(
            db,
            cap,
            Request::Job(command),
            &mut io::empty(),
            &mut Events::to(&mut io::sink()),
        ),
        Command::Job(command @ JobCommand::Follow { .. }) => {
            return streamed(&path, Request::Job(command));
        }
        Command::Job(command) => transport(&path, Request::Job(command)),
        Command::Help { topic } if topic == "openapi" => {
            print(&api().openapi::<Request, Answer>(&[]));
            return ExitCode::SUCCESS;
        }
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
            server.run_streams(&api(), move |request, input, events| {
                handle(db.as_deref(), cap.as_deref(), request, input, events)
            });
            return ExitCode::SUCCESS;
        }
    };
    print(&answer);
    ExitCode::from(answer.exit_code())
}
