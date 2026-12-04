//! `{{name}}`'s effect crate: `handle` answers every command. It reads the
//! world, asks `{{crate}}_core` what to do, and does it; the binary calls it
//! in-process, and with `serve` a server calls it for a client.
// {{#db}}
//!
//! It keeps the tool's store with `agent_cli_runtime::db::Store`, migrated
//! by `{{crate}}_core::STEPS` each time it opens it.
// {{/db}}
// {{#jobs}}
//!
//! `fill` is a job: `handle` queues it, and the runner the runtime spawns,
//! `{{name}} job run <id>`, runs it in checkpointed steps.
// {{/jobs}}
// {{#stream}}
//!
//! `count` is a stream: it reads its input a chunk at a time and emits an
//! event as it goes.
// {{/stream}}

// {{#stream|jobs}}
use std::io::BufRead;
// {{/stream|jobs}}
// {{#db}}
use std::path::PathBuf;
// {{/db}}
// {{#db|stream}}

use agent_cli_runtime::Refusal;
// {{#db}}
use agent_cli_runtime::db::Store;
use agent_cli_runtime::input::Stamped;
// {{/db}}
// {{#jobs}}
use agent_cli_runtime::jobs::{JobCommand, Jobs, Steps};
// {{/jobs}}
// {{#stream|jobs}}
use agent_cli_runtime::stream::Events;
// {{/stream|jobs}}
// {{#db}}
use rusqlite::OptionalExtension;
use rusqlite::TransactionBehavior::{Deferred, Immediate};
// {{/db}}

// Apart from the imports above, so its place does not hang on the name.
// {{/db|stream}}
// {{#db}}
use {{crate}}_core::{Added, BINARY, Finding, Removed, STEPS};
// {{/db}}
use {{crate}}_core::{Answer, Request};
// {{#db}}

/// What the process that runs `handle` was given, on its own machine: where
/// its store is (`--db`; else `{{name}}`'s environment or XDG data
/// directory, as the runtime finds it).
#[derive(Clone, Debug, Default)]
pub struct Process {
    /// `--db`.
    pub db: Option<PathBuf>,
    // {{#jobs}}
    /// `--jobs`: how many jobs may run at once.
    pub jobs: Option<String>,
    // {{/jobs}}
}
// {{/db}}

/// Answers `request`: the one function every command runs through.
// {{#stream|jobs}}
/// A stream command reads `input` and emits on `events`; the others do
/// neither.
// {{/stream|jobs}}
// {{^db}}
// {{^stream}}
pub fn handle(request: Request) -> Answer {
// {{/stream}}
// {{#stream}}
pub fn handle(request: Request, input: &mut dyn BufRead, events: &mut Events<'_>) -> Answer {
// {{/stream}}
// {{/db}}
// {{#db}}
// {{^stream|jobs}}
pub fn handle(process: &Process, request: Request) -> Answer {
// {{/stream|jobs}}
// {{#stream|jobs}}
pub fn handle(
    process: &Process,
    request: Request,
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
// {{/stream|jobs}}
// {{/db}}
    // {{#jobs}}
    // {{^stream}}
    // Only a stream command reads its input, and `job follow` reads none.
    let _ = input;
    // {{/stream}}
    // {{/jobs}}
    match request {
        // {{^db}}
        Request::Doctor => Answer::Doctor {
            findings: Vec::new(),
        },
        // {{/db}}
        // {{#db}}
        Request::Doctor => doctor(process),
        Request::DbExport => export(process).unwrap_or_else(Answer::from),
        Request::Add { text, id, dry_run } => {
            add(process, &text, id, dry_run).unwrap_or_else(Answer::from)
        }
        Request::Remove { id, dry_run } => {
            remove(process, id, dry_run).unwrap_or_else(Answer::from)
        }
        Request::Get { id } => get(process, id).unwrap_or_else(Answer::from),
        // {{/db}}
        // {{#jobs}}
        Request::Fill { wait } => match jobs(process) {
            Ok(jobs) => jobs.submit("/fill", &request, wait),
            Err(refusal) => refusal.into(),
        },
        Request::Job(JobCommand::Follow { job }) => match jobs(process) {
            Ok(jobs) => jobs.follow(&job, events),
            Err(refusal) => refusal.into(),
        },
        Request::Job(command) => match jobs(process) {
            Ok(jobs) => jobs.answer(command, |steps, events, request| match request {
                Request::Fill { .. } => fill(process, steps, events).unwrap_or_else(Answer::from),
                _ => Answer::from(Refusal::BadRequest {
                    message: String::from("only `fill` runs as a job"),
                }),
            }),
            Err(refusal) => refusal.into(),
        },
        // {{/jobs}}
        // {{#stream}}
        Request::Count { every } => count(input, events, every).unwrap_or_else(Answer::from),
        // {{/stream}}
    }
}
// {{#db}}

/// `doctor`: opens the store, migrating it, and reads its table; what
/// stops it is a finding.
fn doctor(process: &Process) -> Answer {
    let read = Store::open(BINARY, process.db.as_deref(), STEPS).and_then(|mut store| {
        store
            .connection()
            .query_row("SELECT count(*) FROM entry", [], |row| row.get::<_, i64>(0))
            .map_err(failed)
    });
    let findings = match read {
        Ok(_) => Vec::new(),
        Err(refusal) => vec![Finding {
            finding: refusal.message(),
            fix: refusal.fix(),
        }],
    };
    Answer::Doctor { findings }
}

/// `db export`: the whole store, as JSON.
fn export(process: &Process) -> Result<Answer, Refusal> {
    let export = Store::open(BINARY, process.db.as_deref(), STEPS)?.export()?;
    Ok(Answer::Exported {
        version: export["version"].clone(),
        tables: export["tables"].clone(),
    })
}

/// `add`: one transaction reads what the store holds for `text` and for
/// `id`, the core decides the answer, and the entry is written unless it is
/// there. With `dry_run` the same reads and the same decision, and no
/// write: its answer is the write's.
fn add(process: &Process, text: &str, id: Option<i64>, dry_run: bool) -> Result<Answer, Refusal> {
    let mut store = Store::open(BINARY, process.db.as_deref(), STEPS)?;
    let transaction = write(&mut store, dry_run)?;
    let (existing, next, taken) = transaction
        .query_row(
            "SELECT (SELECT id FROM entry WHERE text = ?1), coalesce(max(id), 0) + 1, \
             EXISTS (SELECT 1 FROM entry WHERE id = ?2) FROM entry",
            rusqlite::params![text, id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(failed)?;
    let answer = Answer::added(existing, next, id, taken);
    if let (
        false,
        Answer::Added(Stamped(Added {
            id, changed: true, ..
        })),
    ) = (dry_run, &answer)
    {
        transaction
            .execute(
                "INSERT INTO entry (id, text) VALUES (?1, ?2)",
                rusqlite::params![id, text],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
    }
    Ok(answer)
}

/// `remove`: one transaction reads entry `id`'s text, the core decides the
/// answer and its undo, and the entry is deleted if it is there. With
/// `dry_run` the same reads and the same decision, and no write.
fn remove(process: &Process, id: i64, dry_run: bool) -> Result<Answer, Refusal> {
    let mut store = Store::open(BINARY, process.db.as_deref(), STEPS)?;
    let transaction = write(&mut store, dry_run)?;
    let text: Option<String> = transaction
        .query_row("SELECT text FROM entry WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(failed)?;
    let answer = Answer::removed(id, text.as_deref());
    if let (false, Answer::Removed(Removed { changed: true, .. })) = (dry_run, &answer) {
        transaction
            .execute("DELETE FROM entry WHERE id = ?1", [id])
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
    }
    Ok(answer)
}

/// The transaction of a write: it takes the lock before it reads, so no
/// other write comes between its read and its write; a dry run only reads.
fn write(store: &mut Store, dry_run: bool) -> Result<rusqlite::Transaction<'_>, Refusal> {
    let behavior = if dry_run { Deferred } else { Immediate };
    store
        .connection()
        .transaction_with_behavior(behavior)
        .map_err(failed)
}

/// `get`: the entry `id`, its text none when it is not there.
fn get(process: &Process, id: i64) -> Result<Answer, Refusal> {
    let mut store = Store::open(BINARY, process.db.as_deref(), STEPS)?;
    let text = store
        .connection()
        .query_row("SELECT text FROM entry WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(failed)?;
    Ok(Answer::Entry { id, text })
}

/// What SQLite refused, as the runtime's refusal.
fn failed(error: rusqlite::Error) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}
// {{/db}}
// {{#jobs}}

/// The tool's jobs, in its store.
fn jobs(process: &Process) -> Result<Jobs, Refusal> {
    Jobs::new(
        BINARY,
        process.db.as_deref(),
        STEPS,
        process.jobs.as_deref(),
    )
}

/// Resumes every lost job from its last checkpoint, as `serve` does when it
/// starts: the ids it resumed.
pub fn resume_lost(process: &Process) -> Result<Vec<String>, Refusal> {
    jobs(process)?.resume_lost()
}

/// `fill`, a job of two steps, each checkpointed: each adds an entry unless
/// it is there and emits its id. A step may run again after a kill, so each
/// leaves the store as one run would.
fn fill(process: &Process, steps: &mut Steps, events: &mut Events<'_>) -> Result<Answer, Refusal> {
    let mut filled = Vec::new();
    for text in ["one", "two"] {
        filled.push(steps.step(|| {
            let mut store = Store::open(BINARY, process.db.as_deref(), STEPS)?;
            let connection = store.connection();
            connection
                .execute("INSERT OR IGNORE INTO entry (text) VALUES (?1)", [text])
                .map_err(failed)?;
            let id: i64 = connection
                .query_row("SELECT id FROM entry WHERE text = ?1", [text], |row| {
                    row.get(0)
                })
                .map_err(failed)?;
            // Emitted inside the step: a resumed job does not emit it again.
            events.emit(&serde_json::json!({ "entry": id }))?;
            Ok(id)
        })?);
    }
    Ok(Answer::Filled { filled })
}
// {{/jobs}}
// {{#stream}}

/// `count`: the lines and bytes of `input`, read a chunk at a time, an
/// event `{"lines": <n>}` each `every` lines.
fn count(input: &mut dyn BufRead, events: &mut Events<'_>, every: u64) -> Result<Answer, Refusal> {
    let (mut lines, mut bytes) = (0u64, 0u64);
    loop {
        let chunk = input.fill_buf().map_err(|error| Refusal::BadRequest {
            message: error.to_string(),
        })?;
        if chunk.is_empty() {
            return Ok(Answer::Counted { lines, bytes });
        }
        let read = chunk.len();
        for _ in chunk.iter().filter(|&&byte| byte == b'\n') {
            lines += 1;
            if every > 0 && lines % every == 0 {
                events.emit(&serde_json::json!({ "lines": lines }))?;
            }
        }
        input.consume(read);
        bytes += read as u64;
    }
}
// {{/stream}}
