//! `{{name}}`'s effect crate: `handle` answers every command. It reads the
//! world, asks `{{crate}}_core` what to do, and does it; the binary calls it
//! in-process, and with `serve` a server calls it for a client.
// {{#db}}
//!
//! It keeps the tool's store with `agent_cli_runtime::db::Store`, migrated
//! by `{{crate}}_core::STEPS` each time it opens it.
// {{/db}}
// {{#postgres}}
//!
//! It keeps the tool's store on Postgres with `agent_cli_runtime::pg::Store`,
//! migrated by `{{crate}}_core::STEPS` each time it opens it: many servers
//! may share it, so a write locks what it decides from before it reads.
// {{/postgres}}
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
// {{#session}}
//!
//! `login` issues a user a session, kept in the store with
//! `agent_cli_runtime::session::Sessions`, and `session` refreshes, ends and
//! revokes them; a server verifies a caller's access token with
//! [`authenticator`].
// {{/session}}
// {{#operators}}
//!
//! Every command runs through `agent_cli_runtime::operator::Operators`'s
//! `dispatch`, [`local`] in this process and [`served`] on a server: it
//! checks the caller's role against what the command needs, audits every
//! write, and plans `purge`, which is irreversible, before it runs.
// {{/operators}}
// {{#support}}
//!
//! `support` answers a user's feedback and the operators' tickets with
//! `agent_cli_runtime::support::Support`; [`Queued`] queues each reply's
//! push in its transaction, a row of the table `push`.
// {{/support}}

// {{#operators}}
// {{#stream|jobs}}
use std::cell::RefCell;
// {{/stream|jobs}}
// {{/operators}}
// {{#stream|jobs}}
use std::io::BufRead;
// {{/stream|jobs}}
// {{#db|postgres}}
use std::path::PathBuf;
// {{/db|postgres}}
// {{#db|postgres|stream}}

use agent_cli_runtime::Refusal;
// {{#db}}
use agent_cli_runtime::db::Store;
// {{/db}}
// {{#db|postgres}}
use agent_cli_runtime::input::Stamped;
// {{/db|postgres}}
// {{#jobs}}
use agent_cli_runtime::jobs::{JobCommand, Jobs, Steps};
// {{/jobs}}
// {{#operators}}
// {{^session}}
use agent_cli_runtime::operator::{Guard, Mode, Operator, Operators};
// {{/session}}
// {{#session}}
use agent_cli_runtime::operator::{
    AI_SESSION_HEADER, Guard, Mode, Operator, Operators, ROLES, TOKEN_HEADER,
};
// {{/session}}
// {{/operators}}
// {{#postgres}}
use agent_cli_runtime::pg::Store;
// {{/postgres}}
// {{#operators}}
// {{^session}}
use agent_cli_runtime::serve::Call;
// {{/session}}
// {{#session}}
use agent_cli_runtime::serve::{Authenticator, Call, Headers};
// {{/session}}
// {{/operators}}
// {{#session}}
use agent_cli_runtime::session::{Bearer, Reply, SessionCommand, Sessions};
// {{/session}}
// {{#stream|jobs}}
use agent_cli_runtime::stream::Events;
// {{/stream|jobs}}
// {{#support}}
use agent_cli_runtime::support::{Push, Pushed, Support, Tx, Who};
// {{/support}}
// {{#db}}
use rusqlite::OptionalExtension;
use rusqlite::TransactionBehavior::{Deferred, Immediate};
// {{/db}}
// {{#postgres}}
use postgres::{GenericClient, Transaction};
// {{/postgres}}

// Apart from the imports above, so its place does not hang on the name.
// {{/db|postgres|stream}}
// {{#session}}
use {{crate}}_core::Caller;
// {{/session}}
// {{#support}}
use {{crate}}_core::SUPPORT;
// {{/support}}
// {{#db|postgres}}
use {{crate}}_core::{Added, BINARY, Finding, STEPS};
// {{/db|postgres}}
use {{crate}}_core::{Answer, Request};
// {{#db|postgres}}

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
// {{/db|postgres}}

/// Answers `request`: the one function every command runs through.
// {{#stream|jobs}}
/// A stream command reads `input` and emits on `events`; the others do
/// neither.
// {{/stream|jobs}}
// {{^db|postgres}}
// {{^stream}}
pub fn handle(request: Request) -> Answer {
// {{/stream}}
// {{#stream}}
pub fn handle(request: Request, input: &mut dyn BufRead, events: &mut Events<'_>) -> Answer {
// {{/stream}}
// {{/db|postgres}}
// {{#db|postgres}}
// {{^stream|jobs}}
// {{^operators}}
// {{^session}}
pub fn handle(process: &Process, request: Request) -> Answer {
// {{/session}}
// {{#session}}
pub fn handle(process: &Process, caller: &Caller, request: Request) -> Answer {
// {{/session}}
// {{/operators}}
// {{#operators}}
// {{^session}}
pub fn handle(process: &Process, request: Request, mode: Mode) -> Answer {
// {{/session}}
// {{#session}}
pub fn handle(process: &Process, caller: &Caller, request: Request, mode: Mode) -> Answer {
// {{/session}}
// {{/operators}}
// {{/stream|jobs}}
// {{#stream|jobs}}
pub fn handle(
    process: &Process,
    // {{#session}}
    caller: &Caller,
    // {{/session}}
    request: Request,
    // {{#operators}}
    mode: Mode,
    // {{/operators}}
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
// {{/stream|jobs}}
// {{/db|postgres}}
    // {{#jobs}}
    // {{^stream}}
    // Only a stream command reads its input, and `job follow` reads none.
    let _ = input;
    // {{/stream}}
    // {{/jobs}}
    match request {
        // {{^db|postgres}}
        Request::Doctor => Answer::Doctor {
            findings: Vec::new(),
        },
        // {{/db|postgres}}
        // {{#db|postgres}}
        Request::Doctor => doctor(process),
        Request::DbExport => export(process).unwrap_or_else(Answer::from),
        Request::Add { text, id, dry_run } => {
            add(process, &text, id, dry_run).unwrap_or_else(Answer::from)
        }
        Request::Remove { id, dry_run } => {
            remove(process, id, dry_run).unwrap_or_else(Answer::from)
        }
        Request::Get { id } => get(process, id).unwrap_or_else(Answer::from),
        // {{/db|postgres}}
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
        // {{#session}}
        Request::Login { user } => login(process, caller, &user).unwrap_or_else(Answer::from),
        Request::Session(command) => session(process, caller, command),
        Request::Whoami => Answer::Whoami {
            whoami: caller.clone(),
        },
        // {{/session}}
        // {{#operators}}
        Request::Purge { id, .. } => purge(process, id, mode).unwrap_or_else(Answer::from),
        Request::Operator(command) => match operators(process) {
            Ok(operators) => operators.answer(command, mode),
            Err(refusal) => refusal.into(),
        },
        // {{/operators}}
        // {{#support}}
        Request::Support(request) => match support(process) {
            Ok(support) => support.answer(&who(caller), request, mode),
            Err(refusal) => refusal.into(),
        },
        // {{/support}}
    }
}
// {{#db|postgres}}

/// `doctor`: opens the store, migrating it, and reads its table; what
/// stops it is a finding.
fn doctor(process: &Process) -> Answer {
    let read = Store::open(BINARY, process.db.as_deref(), STEPS).and_then(|mut store| {
        // {{#db}}
        store
            .connection()
            .query_row("SELECT count(*) FROM entry", [], |row| row.get::<_, i64>(0))
            .map_err(failed)
        // {{/db}}
        // {{#postgres}}
        store
            .client()
            .query_one("SELECT count(*) FROM entry", &[])
            .map_err(failed)
        // {{/postgres}}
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
    // {{#db}}
    let transaction = write(&mut store, dry_run)?;
    let (existing, next, taken) = transaction
        .query_row(
            "SELECT (SELECT id FROM entry WHERE text = ?1), coalesce(max(id), 0) + 1, \
             EXISTS (SELECT 1 FROM entry WHERE id = ?2) FROM entry",
            rusqlite::params![text, id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(failed)?;
    // {{/db}}
    // {{#postgres}}
    let mut transaction = write(&mut store, dry_run)?;
    let row = transaction
        .query_one(
            "SELECT (SELECT id FROM entry WHERE text = $1), coalesce(max(id), 0) + 1, \
             EXISTS (SELECT 1 FROM entry WHERE id = $2) FROM entry",
            &[&text, &id],
        )
        .map_err(failed)?;
    let (existing, next, taken) = (
        row.try_get(0).map_err(failed)?,
        row.try_get(1).map_err(failed)?,
        row.try_get(2).map_err(failed)?,
    );
    // {{/postgres}}
    let answer = Answer::added(existing, next, id, taken);
    if let (false, Answer::Added(Stamped(added))) = (dry_run, &answer)
        && added.changed
    {
        transaction
            .execute(
                // {{#db}}
                "INSERT INTO entry (id, text) VALUES (?1, ?2)",
                rusqlite::params![added.id, text],
                // {{/db}}
                // {{#postgres}}
                "INSERT INTO entry (id, text) VALUES ($1, $2)",
                &[&added.id, &text],
                // {{/postgres}}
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
    // {{#db}}
    let transaction = write(&mut store, dry_run)?;
    let text = text(&transaction, id)?;
    // {{/db}}
    // {{#postgres}}
    let mut transaction = write(&mut store, dry_run)?;
    let text = text(&mut transaction, id)?;
    // {{/postgres}}
    let answer = Answer::removed(id, text.as_deref());
    if let (false, Answer::Removed(Added { changed: true, .. })) = (dry_run, &answer) {
        transaction
            // {{#db}}
            .execute("DELETE FROM entry WHERE id = ?1", [id])
            // {{/db}}
            // {{#postgres}}
            .execute("DELETE FROM entry WHERE id = $1", &[&id])
            // {{/postgres}}
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
    }
    Ok(answer)
}
// {{#db}}

/// The transaction of a write: it takes the lock before it reads, so no
/// other write comes between its read and its write; a dry run only reads.
fn write(store: &mut Store, dry_run: bool) -> Result<rusqlite::Transaction<'_>, Refusal> {
    let behavior = if dry_run { Deferred } else { Immediate };
    store
        .connection()
        .transaction_with_behavior(behavior)
        .map_err(failed)
}
// {{/db}}
// {{#postgres}}

/// The transaction of a write: it locks the table before it reads, so no
/// other write, from this server or another, comes between its read and
/// its write (`agent-cli help database`); a dry run only reads, and is
/// rolled back when it is dropped.
fn write(store: &mut Store, dry_run: bool) -> Result<Transaction<'_>, Refusal> {
    let mut transaction = store.client().transaction().map_err(failed)?;
    if !dry_run {
        transaction
            .batch_execute("LOCK TABLE entry IN SHARE ROW EXCLUSIVE MODE")
            .map_err(failed)?;
    }
    Ok(transaction)
}
// {{/postgres}}

/// `get`: the entry `id`, its text none when it is not there.
fn get(process: &Process, id: i64) -> Result<Answer, Refusal> {
    let mut store = Store::open(BINARY, process.db.as_deref(), STEPS)?;
    // {{#db}}
    let text = text(store.connection(), id)?;
    // {{/db}}
    // {{#postgres}}
    let text = text(store.client(), id)?;
    // {{/postgres}}
    Ok(Answer::Entry { id, text })
}
// {{#db}}

/// The text of entry `id`, none when it is not there.
fn text(connection: &rusqlite::Connection, id: i64) -> Result<Option<String>, Refusal> {
    connection
        .query_row("SELECT text FROM entry WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(failed)
}

/// What SQLite refused, as the runtime's refusal.
fn failed(error: rusqlite::Error) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}
// {{/db}}
// {{#postgres}}

/// The text of entry `id`, none when it is not there.
fn text(client: &mut impl GenericClient, id: i64) -> Result<Option<String>, Refusal> {
    let row = client
        .query_opt("SELECT text FROM entry WHERE id = $1", &[&id])
        .map_err(failed)?;
    row.map(|row| row.try_get(0)).transpose().map_err(failed)
}

/// What Postgres refused, as the runtime's refusal.
fn failed(error: postgres::Error) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}
// {{/postgres}}
// {{/db|postgres}}
// {{#jobs}}

/// The tool's jobs, in its store.
fn jobs(process: &Process) -> Result<Jobs, Refusal> {
    // {{#db}}
    Jobs::new(
    // {{/db}}
    // {{#postgres}}
    Jobs::postgres(
    // {{/postgres}}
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
            // {{#db}}
            let connection = store.connection();
            connection
                .execute("INSERT OR IGNORE INTO entry (text) VALUES (?1)", [text])
                .map_err(failed)?;
            let id: i64 = connection
                .query_row("SELECT id FROM entry WHERE text = ?1", [text], |row| {
                    row.get(0)
                })
                .map_err(failed)?;
            // {{/db}}
            // {{#postgres}}
            let mut transaction = write(&mut store, false)?;
            transaction
                .execute(
                    "INSERT INTO entry (id, text) SELECT coalesce(max(id), 0) + 1, $1::text \
                     FROM entry ON CONFLICT (text) DO NOTHING",
                    &[&text],
                )
                .map_err(failed)?;
            let id: i64 = transaction
                .query_one("SELECT id FROM entry WHERE text = $1", &[&text])
                .and_then(|row| row.try_get(0))
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            // {{/postgres}}
            // Emitted inside the step: a resumed job does not emit it again.
            events.emit(&serde_json::json!({ "entry": id }))?;
            Ok(id)
        })?);
    }
    Ok(Answer::Filled { filled })
}
// {{/jobs}}
// {{#session}}

/// The tool's sessions, in its store, signed with the keys of
/// `{{env}}SESSION_KEYS`.
fn sessions(process: &Process) -> Result<Sessions, Refusal> {
    // {{#db}}
    Sessions::new(BINARY, process.db.as_deref(), STEPS, None)
    // {{/db}}
    // {{#postgres}}
    Sessions::postgres(BINARY, process.db.as_deref(), STEPS, None)
    // {{/postgres}}
}
// {{^operators}}

/// The authenticator of `serve`: a caller is the user its access token
/// names; `session refresh` and `session logout` are open to anyone.
pub fn authenticator(process: &Process) -> Result<Bearer, Refusal> {
    Ok(sessions(process)?.bearer(&[]))
}
// {{/operators}}

/// `login`: issues `user` a session. The pattern verifies no one, so only
/// the operator, in this process, may: the tool's own login verifies its
/// user (a password, a code sent to them) before it issues, and lists its
/// path as open to `bearer` (`agent-cli help sessions`).
fn login(process: &Process, caller: &Caller, user: &str) -> Result<Answer, Refusal> {
    if *caller != Caller::Operator {
        return Err(Refusal::Forbidden {
            message: String::from("only the operator issues sessions with this login"),
        });
    }
    let issued = sessions(process)?.issue(user)?;
    Ok(Answer::from(Reply::Issued(issued)))
}

/// A `session` command: a user may revoke only their own sessions, and
/// the operator anyone's; a refresh and a logout carry their proof.
fn session(process: &Process, caller: &Caller, command: SessionCommand) -> Answer {
    if let SessionCommand::Revoke { user, .. } = &command {
        let own = matches!(caller, Caller::User(id) if id == user);
        if !own && *caller != Caller::Operator {
            return Answer::from(Refusal::Forbidden {
                message: format!("only {user} or the operator may revoke {user}'s sessions"),
            });
        }
    }
    match sessions(process) {
        Ok(sessions) => sessions.answer(command),
        Err(refusal) => refusal.into(),
    }
}
// {{/session}}
// {{#operators}}

/// `purge`: removes entry `id` for good, as `remove` does, its plan
/// reading what its run would remove and writing nothing.
fn purge(process: &Process, id: i64, mode: Mode) -> Result<Answer, Refusal> {
    match remove(process, id, mode == Mode::Plan)? {
        Answer::Removed(Added { changed, .. }) => Ok(Answer::purged(id, changed)),
        refused => Ok(refused),
    }
}

/// The tool's operators, in its store, with the roles `reader`, `support`
/// and `admin`.
fn operators(process: &Process) -> Result<Operators, Refusal> {
    // {{#db}}
    Operators::new(BINARY, process.db.as_deref(), STEPS)
    // {{/db}}
    // {{#postgres}}
    Operators::postgres(BINARY, process.db.as_deref(), STEPS)
    // {{/postgres}}
}

/// Answers `request`, the command at `path` run in this process, through
/// `dispatch`: its caller the operator of this machine, with the highest
/// role (`agent-cli help operators`).
// {{^stream|jobs}}
pub fn local(process: &Process, path: &str, request: Request) -> Answer {
// {{/stream|jobs}}
// {{#stream|jobs}}
pub fn local(
    process: &Process,
    path: &str,
    request: Request,
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
// {{/stream|jobs}}
    let by = match operators(process) {
        Ok(operators) => operators.local(),
        Err(refusal) => return refusal.into(),
    };
    // {{^session}}
    // {{^stream|jobs}}
    dispatch(process, &by, path, request)
    // {{/stream|jobs}}
    // {{#stream|jobs}}
    dispatch(process, &by, path, request, input, events)
    // {{/stream|jobs}}
    // {{/session}}
    // {{#session}}
    // {{^stream|jobs}}
    dispatch(process, &by, &Caller::Operator, path, request)
    // {{/stream|jobs}}
    // {{#stream|jobs}}
    let caller = Caller::Operator;
    dispatch(process, &by, &caller, path, request, input, events)
    // {{/stream|jobs}}
    // {{/session}}
}

/// Who calls a served command: the operator `dispatch` checks,
// {{#session}}
/// and the caller `handle` takes,
// {{/session}}
/// none for a caller of an open command.
// {{^session}}
pub type Called = Option<Operator>;
// {{/session}}
// {{#session}}
pub type Called = Option<(Operator, Caller)>;
// {{/session}}

/// Answers a served `request` as `call` says: through `dispatch` for the
/// caller its authenticator found, at the command's path; a caller of an
/// open command runs it without.
// {{^stream|jobs}}
pub fn served(process: &Process, call: &Call<Called>, request: Request) -> Answer {
// {{/stream|jobs}}
// {{#stream|jobs}}
pub fn served(
    process: &Process,
    call: &Call<Called>,
    request: Request,
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
// {{/stream|jobs}}
    match &call.identity {
        // {{^session}}
        // {{^stream|jobs}}
        Some(by) => dispatch(process, by, &call.path, request),
        None => handle(process, request, Mode::Run),
        // {{/stream|jobs}}
        // {{#stream|jobs}}
        Some(by) => dispatch(process, by, &call.path, request, input, events),
        None => handle(process, request, Mode::Run, input, events),
        // {{/stream|jobs}}
        // {{/session}}
        // {{#session}}
        // {{^stream|jobs}}
        Some((by, caller)) => dispatch(process, by, caller, &call.path, request),
        None => handle(process, &Caller::Anyone, request, Mode::Run),
        // {{/stream|jobs}}
        // {{#stream|jobs}}
        Some((by, caller)) => dispatch(process, by, caller, &call.path, request, input, events),
        None => handle(process, &Caller::Anyone, request, Mode::Run, input, events),
        // {{/stream|jobs}}
        // {{/session}}
    }
}

/// Answers `request`, the command at `path`, called by `by`, with
/// `handle` once `Operators::dispatch` lets it run: a role below the one
/// it needs is refused, a write is audited, and an irreversible command
/// answers its plan until its plan is confirmed.
// {{^stream|jobs}}
// {{^session}}
fn dispatch(process: &Process, by: &Operator, path: &str, request: Request) -> Answer {
// {{/session}}
// {{#session}}
fn dispatch(
    process: &Process,
    by: &Operator,
    caller: &Caller,
    path: &str,
    request: Request,
) -> Answer {
// {{/session}}
// {{/stream|jobs}}
// {{#stream|jobs}}
fn dispatch(
    process: &Process,
    by: &Operator,
    // {{#session}}
    caller: &Caller,
    // {{/session}}
    path: &str,
    request: Request,
    input: &mut dyn BufRead,
    events: &mut Events<'_>,
) -> Answer {
    // A confirm runs `handle` twice, its plan and its run: each borrows
    // the input and the events in turn.
    let io = RefCell::new((input, events));
// {{/stream|jobs}}
    match operators(process) {
        Ok(operators) => operators.dispatch(by, path, request, |request, mode| {
            // {{^stream|jobs}}
            // {{^session}}
            handle(process, request, mode)
            // {{/session}}
            // {{#session}}
            handle(process, caller, request, mode)
            // {{/session}}
            // {{/stream|jobs}}
            // {{#stream|jobs}}
            let mut io = io.borrow_mut();
            let (input, events) = &mut *io;
            // {{^session}}
            handle(process, request, mode, *input, events)
            // {{/session}}
            // {{#session}}
            handle(process, caller, request, mode, *input, events)
            // {{/session}}
            // {{/stream|jobs}}
        }),
        Err(refusal) => refusal.into(),
    }
}
// {{^session}}

/// The authenticator of `serve`: a caller is the operator its
/// `X-Operator-Token` names; no command is open.
pub fn authenticator(process: &Process) -> Result<Guard, Refusal> {
    Ok(operators(process)?.guard(&[]))
}
// {{/session}}
// {{#session}}

/// The authenticator of `serve`, which verifies either credential: an
/// operator's `X-Operator-Token`, else a user's access token, the user
/// dispatched as `user:<id>` with the least role; `session refresh` and
/// `session logout` are open to anyone.
pub struct Either {
    guard: Guard,
    bearer: Bearer,
}

impl Authenticator for Either {
    type Identity = Called;

    fn open(&self) -> &[&str] {
        self.bearer.open()
    }

    fn anyone(&self) -> Called {
        None
    }

    fn authenticate(&self, headers: &Headers<'_>) -> Result<Called, Refusal> {
        if headers.get(TOKEN_HEADER).is_some() {
            let by = self.guard.authenticate(headers)?;
            return Ok(by.map(|by| (by, Caller::Operator)));
        }
        let user = self.bearer.authenticate(headers)?;
        Ok(user.map(|user| {
            let by = Operator {
                name: format!("user:{user}"),
                role: ROLES[0].to_owned(),
                ai_session: headers.get(AI_SESSION_HEADER).map(str::to_owned),
                // A user's session drives no AI model of the back office's,
                // and never reveals the personal fields it masks.
                ai_model: None,
                reveal: false,
            };
            (by, Caller::User(user))
        }))
    }
}

/// The authenticator of `serve`, verifying an operator's credential or a
/// user's session.
pub fn authenticator(process: &Process) -> Result<Either, Refusal> {
    Ok(Either {
        guard: operators(process)?.guard(&[]),
        bearer: sessions(process)?.bearer(&[]),
    })
}
// {{/session}}
// {{/operators}}
// {{#support}}

/// The tool's support, in its store, held to `SUPPORT`, each reply's push
/// queued by [`Queued`].
fn support(process: &Process) -> Result<Support, Refusal> {
    // {{#db}}
    let support = Support::new(BINARY, process.db.as_deref(), STEPS)?;
    // {{/db}}
    // {{#postgres}}
    let support = Support::postgres(BINARY, process.db.as_deref(), STEPS)?;
    // {{/postgres}}
    Ok(support.limited_to(SUPPORT).pushing(Queued))
}

/// Who calls a `support` command, as support takes it.
fn who(caller: &Caller) -> Who {
    match caller {
        Caller::Operator => Who::Operator,
        Caller::Anyone => Who::Anyone,
        Caller::User(user) => Who::User(user.clone()),
    }
}

/// The pattern's push: each reply sent is a row of the table `push`,
/// written in the reply's transaction, so it is queued if and only if the
/// reply is. The tool's own sends what it queued to the user's devices, as
/// a job of its own (`agent-cli help support`).
struct Queued;

impl Push for Queued {
    fn queue(&self, tx: Tx<'_>, reply: &Pushed) -> Result<(), Refusal> {
        // {{#db}}
        let Tx::Sqlite(connection) = tx;
        connection
            .execute(
                "INSERT INTO push (user_id, message, text) VALUES (?1, ?2, ?3)",
                rusqlite::params![reply.user, reply.message, reply.text],
            )
            .map_err(failed)?;
        // {{/db}}
        // {{#postgres}}
        let Tx::Postgres(client) = tx;
        client
            .execute(
                "INSERT INTO push (user_id, message, text) VALUES ($1, $2, $3)",
                &[&reply.user, &reply.message, &reply.text],
            )
            .map_err(failed)?;
        // {{/postgres}}
        Ok(())
    }
}
// {{/support}}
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
