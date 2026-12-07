//! What every agent-cli tool would otherwise write again, as one library a
//! tool depends on from git, pinned to a commit, with only the features it
//! chose (`agent-cli help capabilities`):
//!
//! - `db`: [`db::Store`], the tool's SQLite store: found at `--db`,
//!   `<NAME>_DB` or the XDG data directory, migrated by the tool's ordered
//!   steps on open, refused when newer than the binary, exported as JSON.
//!   Each store keeps its changes ([`changes`]): a write appends them in
//!   its transaction ([`changes::Log`]), a read answers the store's cursor,
//!   and [`changes::Changes`] answers the `changes` command after one, a
//!   stream with `--follow`; `db` and `postgres` bring `stream` for it.
//! - `changes-command` (in `db` and `postgres`): [`changes::ChangesCommand`]
//!   and its answers alone, with no store, for a client build.
//! - `postgres`: [`pg::Store`], the tool's store on Postgres, for a tool
//!   that runs as many servers sharing one database: found at `--db` or
//!   `<NAME>_DB`, a connection string, migrated, refused and exported as
//!   `db`'s, through the synchronous `postgres` client. A tool chooses
//!   `db` or `postgres`, not both.
//! - `serve`: [`serve::Server`], which serves the tool's `handle` over HTTP,
//!   one `POST` path per command of its clap tree, and [`serve::call`], the
//!   client that carries a `Request` to it and its `Answer` back;
//!   [`serve::Api`] lists those paths, for `<name> help api`, and answers
//!   them as an OpenAPI 3.1 document, for `<name> help openapi`, its
//!   schemas derived from the tool's `Request` and `Answer` by `schemars`.
//!   Behind a load balancer it reads the client's address from its trusted
//!   proxies, answers `/healthz` and `/readyz`, gives each request an id,
//!   and drains on SIGTERM. A tool's own pages are answered beside its
//!   commands by the handler [`serve::Server::pages`] gives it.
//! - `jobs` (beside `db` or `postgres`): [`jobs::Jobs`], a long command
//!   queued as a row of the store and run by a process of its own,
//!   `<name> job run <id>`, with a lease, checkpointed steps, resume and a
//!   cap on how many run; [`jobs::Jobs::new`] runs them in the SQLite
//!   store, [`jobs::Jobs::postgres`] in the Postgres one, where the runners
//!   of every server share the queue;
//!   [`jobs::JobCommand`] is the `job` command a tool mounts; a job's
//!   events are rows of the store, which `job follow` streams.
//! - `job-command` (in `jobs`): [`jobs::JobCommand`] and the answers of
//!   [`jobs::Reply`] alone, with no store: what a client build, which has
//!   no `db`, sends to a server whose tool has `jobs`.
//! - `stream`: [`stream::Events`], the event sink a stream command's
//!   `handle` takes beside its reader; [`stream::here`] runs one on stdin
//!   and stdout, and with `serve` [`stream::call`] carries it to a server,
//!   which [`serve::Server::run_streams`] answers chunked, byte for byte
//!   what a local run prints. `jobs` brings it, for `job follow`.
//! - `files`: [`file::FileArg`], a command's file parameter, `--photo
//!   <path>`, read as the [`File`] its `handle` takes; `serve` brings it,
//!   and carries the file as a part of a `multipart/form-data` body.
//! - `session` (beside `db` or `postgres`, and `serve`):
//!   [`session::Sessions`], a user's sessions in the store: the tool's
//!   login issues a short access token, signed by a key of
//!   `<NAME>_SESSION_KEYS`, and a refresh token kept as its hash;
//!   [`session::SessionCommand`] is the `session` command a tool mounts,
//!   which refreshes one, rotating it and ending the chain of a token used
//!   twice, logs out and revokes a user's; [`session::Bearer`] is the
//!   authenticator that verifies an access token on any server sharing the
//!   store.
//! - `session-command` (in `session`): [`session::SessionCommand`] and the
//!   answers of [`session::Reply`] alone, with no store, for a client build.
//! - `operators` (beside `db` or `postgres`, and `serve`):
//!   [`operator::Operators`], a tool's operators in the store: each
//!   person's credential of a role, which [`operator::Guard`] verifies on
//!   every server; [`operator::Operators::dispatch`] checks each command
//!   against the role it declares ([`operator::Operated`]), answers an
//!   irreversible one's plan until its id is confirmed, masks the personal
//!   fields its `Answer` marks ([`operator::redact`]) unless an allowed role
//!   reveals them, refuses a client driven by a model not admitted, and
//!   appends every write and every reveal to an audit that refuses updates
//!   and deletes;
//!   [`operator::OperatorCommand`] is the `operator` command a tool mounts.
//! - `operator-command` (in `operators`): the command, its answers,
//!   [`operator::Operated`], [`operator::Reveal`] and [`operator::headers`],
//!   the client's credential and model, alone, with no store, for a client build.
//! - `support` (beside `db` or `postgres`, `serve` and `operators`):
//!   [`support::Support`], a tool's support in the store: a user's
//!   feedback, with its screenshots and diagnostics as files, opens a
//!   ticket; the operators list, show, reply to and close tickets; a reply,
//!   irreversible and so planned first, is a message of the user's inbox,
//!   beside the tool's own system messages ([`support::Support::notify`]),
//!   and its push is queued by the tool's own [`support::Push`], inside the
//!   reply's transaction; what the user gave is marked personal; a user's
//!   support is deleted with their account
//!   ([`support::Support::delete_user`]).
//! - `support-command` (in `support`): [`support::SupportCommand`], its
//!   request and its answers alone, with no store, for a client build.
//! - `input`: [`input::read`], the one reader of another command's answer,
//!   given as a file or on stdin: its type the producing command's answer,
//!   its kind and version admitted and every field known, or refused;
//!   [`input::Stamped`] prints an answer with its kind and version.
//! - `cluster`: [`cluster::Cluster`], a throwaway Postgres cluster for the
//!   tests of a tool with `postgres`, of the Postgres its `tests/postgres.sh`
//!   names.
//!
//! With no feature it is the [`Refusal`] table and the answer it makes.
//! Everything it decides is in `agent-cli-runtime-pure`, which Flux checks;
//! this crate reads the world, asks it, and acts.
//!
//! `tests/bin/notes.rs` is a tool wired to it, and `tests/tool.rs` runs it,
//! in its own process and against a served copy of itself.

#[cfg(feature = "changes-command")]
pub mod changes;
#[cfg(feature = "cluster")]
pub mod cluster;
pub use agent_cli_runtime_pure::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[cfg(feature = "db")]
pub mod db;
pub mod file;
pub use file::File;
#[cfg(feature = "input")]
pub mod input;
#[cfg(feature = "job-command")]
pub mod jobs;
#[cfg(feature = "serve")]
mod multipart;
#[cfg(feature = "operator-command")]
pub mod operator;
#[cfg(any(feature = "operators", feature = "db", feature = "postgres"))]
mod personal;
#[cfg(feature = "postgres")]
pub mod pg;
#[cfg(feature = "serve")]
pub mod serve;
#[cfg(feature = "session-command")]
pub mod session;
#[cfg(feature = "stream")]
pub mod stream;
#[cfg(feature = "support-command")]
pub mod support;
#[cfg(any(feature = "session", feature = "operators"))]
mod token;

/// What says where tool `name`'s store is, read from this process's
/// environment and home directory.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) fn places(name: &str) -> Places {
    Places::read(name, |var| std::env::var_os(var), std::env::home_dir())
}

/// The database's or the file system's failure, as the runtime's refusal.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) fn store_failed(error: impl std::fmt::Display) -> Refusal {
    Refusal::Store {
        message: error.to_string(),
    }
}

/// The key of `runtime_config` that holds the version of its guard's steps
/// (each store's `KEPT_STEPS`): what refuses a tool's delete of the rows the
/// runtime keeps its versions in.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) const KEPT_VERSION: &str = "runtime_config.version";

/// A store's tables, `every` of them, split into the tool's own and the
/// runtime's: those named in `kept`, the tables of the store's versions,
/// and those the runtime's steps (`runtime`, each list and its version's
/// key) make, the name after each `CREATE TABLE`. So no list of the
/// runtime's tables is kept by hand.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) fn split(
    every: Vec<String>,
    kept: &[&str],
    runtime: &[(&[&str], &str)],
) -> (Vec<String>, Vec<String>) {
    let made: Vec<&str> = runtime
        .iter()
        .flat_map(|(steps, _)| made(steps))
        .chain(kept.iter().copied())
        .collect();
    every
        .into_iter()
        .partition(|name| !made.contains(&name.as_str()))
}

/// The tables a wipe empties (`agent-cli help database`, "The runtime's
/// tables"), by name: the tool's own of `every`, as [`split`] answers them,
/// and of the runtime's those `changes`, the runtime's steps of the user's
/// data, make. So a tool names no table of the runtime's for its wipe.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) fn wiped(
    every: Vec<String>,
    kept: &[&str],
    runtime: &[(&[&str], &str)],
    changes: &[&str],
) -> Vec<String> {
    let changes: Vec<&str> = made(changes).collect();
    let (mut wiped, theirs) = split(every, kept, runtime);
    wiped.extend(
        theirs
            .into_iter()
            .filter(|name| changes.contains(&name.as_str())),
    );
    wiped.sort_unstable();
    wiped
}

/// The tables `steps` make: the name after each `CREATE TABLE`.
#[cfg(any(feature = "db", feature = "postgres"))]
fn made<'a>(steps: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    steps
        .iter()
        .flat_map(|step| step.split("CREATE TABLE ").skip(1))
        .filter_map(|rest| rest.split([' ', '(', '\n']).next())
}

/// `bytes` in lowercase hex: a blob's value in a store's export.
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What a command's answer derives, so that it is derived once, in the
/// tool's pure crate, and a local run and a served one answer the same.
pub trait Outcome {
    /// The process's exit code: 0 for an answer, non-zero for a refusal.
    fn exit_code(&self) -> u8;
    /// The status a server answers it with.
    fn http_status(&self) -> u16;
}

/// How a write is undone, which it answers beside `changed` (`agent-cli
/// help state`): a write's answer holds it as
/// `#[serde(default, skip_serializing_if = "Undo::is_unchanged")] undo: Undo`,
/// and, when it is [`Undo::Irreversible`], an `irreversible` beside it that
/// says why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Undo {
    /// The write changed nothing: it answers no `undo`.
    #[default]
    #[serde(skip)]
    Unchanged,
    /// The command lines, in order, that put the world back as it was:
    /// each a write of the tool, idempotent, with `--dry-run`, carrying no
    /// secret value: a secret comes back from a sealed copy the line names.
    Lines(Vec<String>),
    /// The write cannot be undone: `"undo": null`.
    Irreversible,
}

/// Its schema is one, `{"type": ["array", "null"], "items": {"type":
/// "string"}}`, never the `anyOf` of an array and `null` a derive gives: a
/// client generator (swift-openapi-generator) drops a property of that
/// `anyOf`, and its client then refuses every answer that holds one.
impl JsonSchema for Undo {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Undo".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "How the write is undone: the command lines that put the world back, in order, or `null` when it cannot be undone. Left out when the write changed nothing.",
            "type": ["array", "null"],
            "items": { "type": "string" },
        })
    }
}

impl Undo {
    /// Whether the write changed nothing, so its answer leaves `undo` out.
    pub fn is_unchanged(&self) -> bool {
        *self == Undo::Unchanged
    }
}

/// One fault of a refusal, as the output contract prints it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Fault {
    /// The refusal's code, e.g. `store_newer`.
    #[schemars(schema_with = "runtime_code")]
    pub code: String,
    /// What was refused.
    pub message: String,
    /// The one thing to do about it.
    pub fix: String,
}

/// A refused answer as the output contract prints it:
/// `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Refused {
    /// The summary.
    pub error: String,
    /// Every fault, each with its fix.
    pub faults: Vec<Fault>,
}

impl From<Refusal> for Refused {
    fn from(refusal: Refusal) -> Refused {
        let (message, fix) = refusal.said();
        let fault = Fault {
            code: refusal.code().to_owned(),
            message,
            fix,
        };
        Refused {
            error: fault.message.clone(),
            faults: vec![fault],
        }
    }
}

impl Outcome for Refused {
    fn exit_code(&self) -> u8 {
        REFUSED
    }

    /// The status of its first fault's code ([`status_of`]).
    fn http_status(&self) -> u16 {
        status_of(self.faults.first().map_or("", |fault| fault.code.as_str()))
    }
}

/// The JSON Schema of a fault's code: one of the runtime's refusal codes,
/// then one of `own`, a tool's own table of refusals, in their order, each
/// once.
pub fn code_schema(own: &[Entry]) -> schemars::Schema {
    let mut codes: Vec<&str> = Vec::new();
    for entry in Refusal::ENTRIES.iter().chain(own) {
        if !codes.contains(&entry.name) {
            codes.push(entry.name);
        }
    }
    schemars::json_schema!({ "type": "string", "enum": codes })
}

/// The schema of [`Fault::code`]: a runtime fault has only the runtime's
/// codes.
fn runtime_code(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    code_schema(&[])
}
