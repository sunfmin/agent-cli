//! What `agent-cli-runtime` decides, with no I/O, checked by Flux: where a
//! tool's store is, which migration step its store needs next, whether an
//! address may be listened on, which path a command has, what a job's status
//! is and what each job command may do with it, what a session admits and
//! what a refresh does, what an operator's role admits and whether a plan
//! may be confirmed, what a personal field shows unrevealed and which AI
//! models a server admits, how much feedback support takes and who may
//! read which inbox, and every refusal with its
//! fix, HTTP status and exit code. `agent-cli-runtime` reads the
//! world, asks these functions, and acts.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use std::{
    net::{IpAddr, SocketAddr},
    path::PathBuf,
};

use agent_help::Help;

mod changes;
pub use changes::{
    CHANGES_LIMIT, DAY_MS, RETENTION_DAYS, admitted, cursor_after, cursor_of, cursor_seq,
    prune_before, retention_ms,
};
mod operator;
pub use operator::{
    Credential, HeldPlan, Kind, Needs, OPERATOR_MS, PLAN_MS, Plan, ROLES, SUMMARY_MAX,
    admits_operator, confirms, known_role, permits, summary_len,
};
mod personal;
pub use personal::{PERSONAL, REDACTED, SECRET, mask, model_allowed, models, reveals};
mod session;
mod support;
pub use session::{
    ACCESS_MS, Held, KEY_MIN, REFRESH_MS, Refresh, SESSION_OPEN, admits, expiry, is_key_id,
    not_before, refresh, session_keys,
};
pub use support::{
    Attaching, LIMITS, Limits, State, Who, admits_files, inbox_of, operator_only, text_of, user_of,
};

/// A table of refusals, such as [`Refusal`], and each of its entries: what a
/// tool's `help openapi` lists its codes from.
pub use agent_help::{Entry, Table};

/// The exit code of every refusal: a refusal exits non-zero, and the runtime
/// has no command whose job is to fail a hook.
pub const REFUSED: u8 = 1;

/// The exit code of a wait that ended before its job did: the answer is the
/// job's state, and the job goes on.
pub const TIMED_OUT: u8 = 3;

/// The one method of a tool's HTTP API: every command is a `POST` of its
/// `Request` to its path.
pub const METHOD: &str = "POST";

/// The content type of a command's request and answer bodies.
pub const JSON: &str = "application/json";

/// The content type of a stream command's bodies: one JSON value per line.
pub const NDJSON: &str = "application/x-ndjson";

/// The content type of the body of a command with a file parameter: the
/// `Request` as the part `request`, each file as the part its parameter
/// names.
pub const MULTIPART: &str = "multipart/form-data";

/// The name of the part that holds the `Request` in a [`MULTIPART`] body.
pub const REQUEST_PART: &str = "request";

/// The content type of a file whose name says nothing of what it holds.
pub const OCTETS: &str = "application/octet-stream";

/// The most bytes a request's JSON may be, the body of a command or the
/// part [`REQUEST_PART`]: a server reads no more of it before it refuses.
pub const REQUEST_MAX: u64 = 1024 * 1024;

/// Why agent-cli-runtime refused: the codes a tool with `db` or `serve` may
/// answer besides its own, each with its fix.
#[derive(Clone, Debug, PartialEq, Eq, Help)]
pub enum Refusal {
    /// The store is at a version newer than this binary knows: a newer version of the tool wrote it, and an older one never writes it. Upgrade the tool, then run the command again.
    StoreNewer { store: i64, known: usize },
    /// Nothing says where the store is: no `--db`, no `<NAME>_DB`, no `XDG_DATA_HOME` and no home directory. Pass `--db <path>`.
    NoStorePath { env: String },
    /// Nothing says which Postgres database is the store of a tool with `postgres`: no `--db` and no `<NAME>_DB`, and it has no default. Pass `--db <url>`.
    NoStoreUrl { env: String },
    /// SQLite or Postgres could not open, migrate, read or write the store; the message is the database's.
    Store { message: String },
    /// The listen address is not an IP address and a port, such as `127.0.0.1:7878`.
    BadListen { listen: String },
    /// The address could not be listened on, such as a port another process holds; the message is the system's.
    ListenFailed { listen: String, message: String },
    /// The listen address is not loopback, and the server has no authenticator. A tool serves another machine only with the authenticator its own decision record on auth decides; until then it listens on `127.0.0.1`.
    NotLoopback { listen: String },
    /// A trusted proxy is not an IP address or a network in CIDR notation, such as `10.0.0.0/8`: a server reads the client's address from `X-Forwarded-For` only when the request comes from one.
    BadProxy { given: String },
    /// The server is not ready to take requests: it is draining, having been sent SIGTERM, or its store does not answer. A load balancer sends the request to another server; the message says which.
    NotReady { message: String },
    /// The request carries no credential, and its command needs the caller's identity: every command but those the tool declares open does.
    NoCredential,
    /// The request's credential is not one the server knows, such as a token it never issued or one revoked; the message is the tool's authenticator's.
    BadCredential { message: String },
    /// The request's credential expired; the message is the tool's authenticator's.
    CredentialExpired { message: String },
    /// The caller is known, and may not do this; the message is the tool's authenticator's.
    Forbidden { message: String },
    /// The refresh token was used before: someone else holds a copy of it. The whole session it belongs to was ended, the copy's and the caller's alike.
    RefreshReused,
    /// The tool has sessions and nothing gives its signing keys: no `<NAME>_SESSION_KEYS`.
    NoSessionKeys { env: String },
    /// The session signing keys are not `<id>=<key>`, comma-separated, each id letters, digits, `-` and `_` given once, each key base64 of at least 32 bytes.
    BadSessionKeys { env: String, message: String },
    /// The operator's role does not admit the command: it needs the role named, or one above it among the tool's roles.
    RoleNeeded { needs: String, has: String },
    /// The role is not one of the tool's: an operator's credential is issued for one of the roles it lists, least first.
    UnknownRole { role: String, roles: String },
    /// The operator asked to reveal personal fields, and their role does not admit it: it needs the role named, or one above it among the tool's roles. Without the reveal the same command answers them masked.
    RevealForbidden { needs: String, has: String },
    /// The server admits clients driven only by the AI models it lists, and this client declared none of them: the model it named, or none.
    ModelNotAllowed { model: String, allowed: String },
    /// The answer could not be read back as its own type once its personal fields were masked: nothing of it was sent. The tool's marks are wrong, such as one on a field that is not text.
    Unredactable { message: String },
    /// No plan has this id: the plan-id given to `--confirm` is not one an irreversible command answered, or the store dropped it.
    NoPlan { plan: String },
    /// The plan was confirmed once already: a plan runs once.
    PlanUsed { plan: String },
    /// The plan's time to be confirmed has passed: what it was planned on may have changed since.
    PlanExpired { plan: String },
    /// The confirmed call is not the one planned: another operator, command or request, or what the command would do now is not what its plan said.
    PlanChanged { plan: String, what: String },
    /// The feedback or reply has no text: it says nothing support can read or answer.
    EmptyText { what: String },
    /// The feedback or reply is longer than the tool's support takes, in characters.
    TextTooLong { what: String, limit: usize },
    /// The feedback has more screenshots than the tool's support takes.
    TooManyScreenshots { given: usize, limit: usize },
    /// A screenshot is not an image: its content type, which its name's extension or its part says, is not `image/…`.
    NotAnImage { name: String, content_type: String },
    /// An operator read an inbox without naming whose: a user's inbox is named by `--user <id>`.
    NoUser,
    /// No ticket has this id.
    NoTicket { ticket: i64 },
    /// No message of the caller's inbox has this id: another user's is none of theirs.
    NoMessage { message: i64 },
    /// No attachment of a ticket has this id.
    NoAttachment { attachment: i64 },
    /// No command has this method and path: every command is a `POST` to the path `<name> help api` lists.
    UnknownPath { method: String, path: String },
    /// The request's body is not a request of this tool, as JSON.
    BadRequest { message: String },
    /// The request's JSON, or a file a command takes, is larger than it may be: a file's limit is the tool's own, the same for a file read here and one served, and a server refuses as soon as it has read past it.
    TooLarge { what: String, limit: u64 },
    /// The file a command's file parameter names could not be read, such as one that does not exist; the message is the system's.
    BadFile { path: String, message: String },
    /// The server named by `--server` or `<NAME>_SERVER` could not be reached.
    Unreachable { server: String, message: String },
    /// The server answered with something that is not this tool's answer, as JSON: it is not this tool's server, or not the same version.
    BadAnswer { status: u16, message: String },
    /// No job has this id in the store.
    NoSuchJob { job: String },
    /// Only a lost job is resumed: one queued or running goes on by itself, and one that ended stays ended.
    NotLost { job: String, status: String },
    /// The job ended before it was cancelled.
    JobEnded { job: String, status: String },
    /// The job's runner stopped beating its lease: nothing runs it now. Resume it, and it goes on from its last checkpoint.
    JobLost { job: String },
    /// The job was lost in a step that cannot be repeated (a payment, a message sent), so it was not resumed past it: whether the step happened is unknown.
    LostUnrepeatable { job: String, step: u32 },
    /// The job was cancelled before it ended.
    JobCancelled { job: String },
    /// The number of jobs that may run at once is not a whole number above 0.
    BadCap { given: String },
    /// A job's lease is not a whole number of milliseconds above 0.
    BadLease { given: String },
    /// The cursor is not one a read or `changes` answered: it is opaque, handed out by the tool and given back as it was.
    BadCursor { cursor: String },
    /// The changes after the cursor were pruned: the store keeps its changes for a while, and the cursor is older than what it keeps. Read the store whole again and take the cursor that read answers.
    CursorExpired { cursor: String, kept: String },
    /// The store's retention of its changes is not a whole number of days above 0.
    BadRetention { given: String },
    /// The reader of a stream command's output closed it before its answer, such as `| head -1`: the command stopped there, and nothing more is printed.
    Closed,
    /// The input is not one JSON object of the answer the command reads: it could not be read, is not JSON, is more than one value, or a field has another type. The message names which.
    BadInput { from: String, message: String },
    /// The input's `kind` is not the answer this command reads: another command's answer was given, or one that names no kind.
    UnknownKind { kind: String, known: String },
    /// The input's format `version` is not the one this command reads: its producer is another version of the tool.
    UnknownVersion {
        kind: String,
        version: String,
        known: u32,
    },
    /// The input has a field the answer this command reads does not. It is never ignored: it may change what the answer means.
    UnknownField { kind: String, field: String },
}

impl Refusal {
    /// The refusal's code, as a tool prints it, e.g. `store_newer`.
    pub fn code(&self) -> &'static str {
        self.entry().name
    }

    /// What was refused, in one sentence.
    pub fn message(&self) -> String {
        self.said().0
    }

    /// The one thing to do about it.
    pub fn fix(&self) -> String {
        self.said().1
    }

    /// Its message and its fix, side by side.
    pub fn said(&self) -> (String, String) {
        let (message, fix) = match self {
            Refusal::StoreNewer { store, known } => (
                format!("the store is at version {store}, and this binary knows versions 0 to {known}"),
                "upgrade the tool to the version that wrote the store, then run the command again".to_owned(),
            ),
            Refusal::NoStorePath { env } => (
                format!("no --db, no {env}, no XDG_DATA_HOME and no home directory say where the store is"),
                format!("pass --db <path>, or set {env}"),
            ),
            Refusal::NoStoreUrl { env } => (
                format!("no --db and no {env} say which Postgres database is the store"),
                format!("pass --db <url>, such as postgres://user@host/db, or set {env}"),
            ),
            Refusal::Store { message } => (
                format!("the store: {message}"),
                "check that the store's path is a file this user can write, or its URL a Postgres database this user can write, then run the command again".to_owned(),
            ),
            Refusal::BadListen { listen } => (
                format!("{listen} is not an IP address and a port"),
                "listen on an IP address and a port, such as 127.0.0.1:7878".to_owned(),
            ),
            Refusal::ListenFailed { listen, message } => (
                format!("{listen} could not be listened on: {message}"),
                "listen on a port no other process holds, or on port 0 for a free one".to_owned(),
            ),
            Refusal::NotLoopback { listen } => (
                format!("{listen} is not a loopback address, and the server has no authenticator"),
                "listen on 127.0.0.1, or serve with the tool's authenticator, which its own decision record on auth decides".to_owned(),
            ),
            Refusal::BadProxy { given } => (
                format!("{given} is not an IP address or a network in CIDR notation"),
                "name each trusted proxy as an IP address or a network, such as 10.0.0.0/8 or fd00::/8".to_owned(),
            ),
            Refusal::NotReady { message } => (
                format!("the server is not ready: {message}"),
                "send the request to another server, or again once this one is ready".to_owned(),
            ),
            Refusal::NoCredential => (
                "the request carries no credential, and its command needs the caller's identity".to_owned(),
                "send the credential the tool's login gives, as its help says (such as `Authorization: Bearer <token>`)".to_owned(),
            ),
            Refusal::BadCredential { message } => (
                format!("the request's credential is not one the server knows: {message}"),
                "log in again for a credential the server knows".to_owned(),
            ),
            Refusal::CredentialExpired { message } => (
                format!("the request's credential expired: {message}"),
                "log in again, or renew the credential as the tool's help says".to_owned(),
            ),
            Refusal::Forbidden { message } => (
                format!("the caller may not do this: {message}"),
                "call it as a caller allowed to, as the tool's help says".to_owned(),
            ),
            Refusal::RefreshReused => (
                "the refresh token was used before, so someone else holds a copy: its session was ended".to_owned(),
                "log in again; if no one else should hold the token, find where it leaked".to_owned(),
            ),
            Refusal::NoSessionKeys { env } => (
                format!("no {env} gives the session signing keys"),
                format!("set {env} to `<id>=<key>`, the key 32 random bytes in base64 (`openssl rand -base64 32`), from the tool's secrets"),
            ),
            Refusal::BadSessionKeys { env, message } => (
                format!("{env} is not a list of session signing keys: {message}"),
                format!("set {env} to `<id>=<key>`, comma-separated, the signing key first, each key at least 32 bytes in base64"),
            ),
            Refusal::RoleNeeded { needs, has } => (
                format!("the operator's role is {has}, and the command needs {needs} or a role above it"),
                format!("run it as an operator whose role is {needs} or above, or ask an admin for such a credential"),
            ),
            Refusal::UnknownRole { role, roles } => (
                format!("{role} is not one of the tool's roles: {roles}"),
                format!("give one of {roles}"),
            ),
            Refusal::RevealForbidden { needs, has } => (
                format!("the operator's role is {has}, and revealing personal fields needs {needs} or a role above it"),
                format!("call it without the reveal for its personal fields masked, or as an operator whose role is {needs} or above"),
            ),
            Refusal::ModelNotAllowed { model, allowed } => (
                if model.is_empty() {
                    format!("the client declares no model, and the server admits only clients driven by {allowed}")
                } else {
                    format!("the client is driven by {model}, and the server admits only {allowed}")
                },
                "drive the client with a model the server admits, and declare it as <NAME>_AI_MODEL".to_owned(),
            ),
            Refusal::Unredactable { message } => (
                format!("the answer could not be masked as its own type: {message}"),
                "mark only text fields personal, then run the command again".to_owned(),
            ),
            Refusal::NoPlan { plan } => (
                format!("no plan has the id {plan}"),
                "run the command again without --confirm for its plan, then confirm that plan's id".to_owned(),
            ),
            Refusal::PlanUsed { plan } => (
                format!("the plan {plan} was confirmed once already"),
                "run the command again without --confirm for a new plan, if it is to run again".to_owned(),
            ),
            Refusal::PlanExpired { plan } => (
                format!("the plan {plan} expired before it was confirmed"),
                "run the command again without --confirm for a new plan, read it, then confirm it".to_owned(),
            ),
            Refusal::PlanChanged { plan, what } => (
                format!("the plan {plan} does not hold: {what}"),
                "run the command again without --confirm for a new plan, read it, then confirm it with the same request".to_owned(),
            ),
            Refusal::EmptyText { what } => (
                format!("the {what} has no text"),
                format!("write what the {what} says"),
            ),
            Refusal::TextTooLong { what, limit } => (
                format!("the {what} is longer than {limit} characters"),
                format!("write the {what} in at most {limit} characters"),
            ),
            Refusal::TooManyScreenshots { given, limit } => (
                format!("the feedback has {given} screenshots, more than {limit}"),
                format!("attach at most {limit}, those that show it best"),
            ),
            Refusal::NotAnImage { name, content_type } => (
                format!("the screenshot {name} is {content_type}, not an image"),
                "attach the screenshot as the PNG or JPEG the device saved".to_owned(),
            ),
            Refusal::NoUser => (
                "an operator reads a user's inbox, and none was named".to_owned(),
                "name the user with --user <id>".to_owned(),
            ),
            Refusal::NoTicket { ticket } => (
                format!("no ticket has the id {ticket}"),
                "run `<name> support tickets` for the tickets there are".to_owned(),
            ),
            Refusal::NoMessage { message } => (
                format!("no message of this inbox has the id {message}"),
                "run `<name> support inbox` for its messages".to_owned(),
            ),
            Refusal::NoAttachment { attachment } => (
                format!("no attachment has the id {attachment}"),
                "run `<name> support show --ticket <id>` for a ticket's attachments".to_owned(),
            ),
            Refusal::UnknownPath { method, path } => (
                format!("no command answers {method} {path}"),
                format!("{METHOD} to one of the paths `<name> help api` lists"),
            ),
            Refusal::BadRequest { message } => (
                format!("the request is not one this tool reads: {message}"),
                "send the request the tool's own client sends: run the same command with --server".to_owned(),
            ),
            Refusal::TooLarge { what, limit } => (
                format!("{what} is larger than the {limit} bytes it may be"),
                format!("give one of at most {limit} bytes"),
            ),
            Refusal::BadFile { path, message } => (
                format!("the file {path} could not be read: {message}"),
                "give the path of a file this user can read".to_owned(),
            ),
            Refusal::Unreachable { server, message } => (
                format!("the server {server} could not be reached: {message}"),
                "start the server with `<name> serve`, or check --server".to_owned(),
            ),
            Refusal::BadAnswer { status, message } => (
                format!("the server answered HTTP {status} with something that is not this tool's answer: {message}"),
                "point --server at a server of this tool, at the same version as this binary".to_owned(),
            ),
            Refusal::NoSuchJob { job } => (
                format!("no job {job} is in the store"),
                "run `<name> job list` for the jobs there are".to_owned(),
            ),
            Refusal::NotLost { job, status } => (
                format!("job {job} is {status}, not lost"),
                format!("run `<name> job wait {job}` for its answer"),
            ),
            Refusal::JobEnded { job, status } => (
                format!("job {job} already ended: {status}"),
                format!("run `<name> job wait {job}` for its answer"),
            ),
            Refusal::JobLost { job } => (
                format!("job {job} is lost: its runner stopped beating its lease"),
                format!("run `<name> job resume {job}`"),
            ),
            Refusal::LostUnrepeatable { job, step } => (
                format!("job {job} was lost in step {step}, which cannot be repeated"),
                "check whether that step happened, then run the command again".to_owned(),
            ),
            Refusal::JobCancelled { job } => (
                format!("job {job} was cancelled"),
                "run the command again".to_owned(),
            ),
            Refusal::BadCap { given } => (
                format!("{given} is not a number of jobs above 0"),
                "give a whole number above 0, such as 2".to_owned(),
            ),
            Refusal::BadLease { given } => (
                format!("{given} is not a lease of milliseconds above 0"),
                "give a whole number of milliseconds above 0, such as 10000".to_owned(),
            ),
            Refusal::BadCursor { cursor } => (
                format!("{cursor} is not a cursor a read or `changes` answered"),
                "pass the cursor a read or `<name> changes` answered, as it was".to_owned(),
            ),
            Refusal::CursorExpired { cursor, kept } => (
                format!("the changes after {cursor} were pruned: the store keeps those after {kept}"),
                "read the store whole again, then `<name> changes --since` the cursor that read answers".to_owned(),
            ),
            Refusal::BadRetention { given } => (
                format!("{given} is not a retention of days above 0"),
                "keep the changes a whole number of days above 0, such as 7".to_owned(),
            ),
            Refusal::Closed => (
                "the stream's reader closed it before its answer".to_owned(),
                "read a stream to its last line, its answer".to_owned(),
            ),
            Refusal::BadInput { from, message } => (
                format!("the input {from} is not one answer this command reads: {message}"),
                "give it the answer, one JSON object, of the command its help names".to_owned(),
            ),
            Refusal::UnknownKind { kind, known } => (
                format!("the input is a {kind} answer, and this command reads {known}"),
                format!("give it the answer of the command that answers {known}"),
            ),
            Refusal::UnknownVersion {
                kind,
                version,
                known,
            } => (
                format!(
                    "the input is {kind} at format version {version}, and this command reads version {known}"
                ),
                "run the command that produced it and this one at the same version of the tool"
                    .to_owned(),
            ),
            Refusal::UnknownField { kind, field } => (
                format!("the input has the field {field}, which no {kind} answer has"),
                format!(
                    "give it a {kind} answer as its producer printed it, at the same version of the tool"
                ),
            ),
        };
        (message, fix)
    }

    /// The HTTP status a server answers this refusal with.
    pub fn http_status(&self) -> u16 {
        status_of(self.code())
    }
}

/// The HTTP status of the refusal whose code is `code`: the one home of each
/// refusal's status, so a client that reads only the code derives the same
/// status its server sent. A code this table does not know is a 500.
pub fn status_of(code: &str) -> u16 {
    match code {
        "no_store_path" | "no_store_url" | "bad_listen" | "not_loopback" | "bad_proxy"
        | "bad_request" | "bad_file" | "bad_cap" | "bad_lease" | "bad_cursor" | "bad_retention"
        | "bad_input" | "unknown_kind" | "unknown_version" | "unknown_field" | "unknown_role" => {
            400
        }
        "empty_text" | "text_too_long" | "too_many_screenshots" | "not_an_image" | "no_user" => 400,
        "no_credential" | "bad_credential" | "credential_expired" | "refresh_reused" => 401,
        "forbidden" | "role_needed" | "reveal_forbidden" | "model_not_allowed" => 403,
        "too_large" => 413,
        "unknown_path" | "no_such_job" | "no_plan" | "no_ticket" | "no_message"
        | "no_attachment" => 404,
        "store_newer" | "not_lost" | "job_ended" | "job_lost" | "lost_unrepeatable"
        | "job_cancelled" | "plan_used" | "plan_expired" | "plan_changed" => 409,
        "unreachable" | "bad_answer" => 502,
        "cursor_expired" => 410,
        "not_ready" => 503,
        // No one reads it: the client that would have closed the request.
        "closed" => 499,
        _ => 500,
    }
}

/// The environment variable of tool `name` that holds `what`, agent-help's,
/// whose `--db` help names it.
pub use agent_help::env_name;

/// What may say where a tool's store is besides `--db`, agent-help's.
pub use agent_help::Places;

/// `--db <PATH>`, the tool's store, agent-help's.
pub use agent_help::Db;

/// `--dry-run`, agent-help's, which a write of the runtime's takes.
pub use agent_help::DryRun;

/// The path of tool `name`'s store, `db` its `--db`, as agent-help's
/// [`Db::path`] says: `no_store_path` when nothing says where it is.
pub fn store_path(name: &str, db: &Db, places: &Places) -> Result<PathBuf, Refusal> {
    db.path(name, places).ok_or_else(|| Refusal::NoStorePath {
        env: env_name(name, "DB"),
    })
}

/// The connection string of a tool's Postgres store: `--db`, else
/// `<NAME>_DB`, as [`Db::path`] reads them; it has no default, a server
/// being no place a tool can guess: `no_store_url`. Of `places` it reads
/// only `env_db`.
pub fn store_url(name: &str, db: &Db, places: &Places) -> Result<PathBuf, Refusal> {
    let places = Places {
        env_db: places.env_db.clone(),
        ..Places::default()
    };
    db.path(name, &places).ok_or_else(|| Refusal::NoStoreUrl {
        env: env_name(name, "DB"),
    })
}

/// The index, in a tool's list of `steps` migration steps, of the step a
/// store at `version` (SQLite's `user_version`) runs next: none when it is
/// at the last step's version. Step `i` takes the store to version `i + 1`.
/// A store past every step, or at a version below 0, was not written by this
/// binary: `store_newer`.
pub fn next_step(version: i64, steps: usize) -> Result<Option<usize>, Refusal> {
    let newer = Refusal::StoreNewer {
        store: version,
        known: steps,
    };
    let Ok(at) = usize::try_from(version) else {
        return Err(newer);
    };
    if at < steps {
        Ok(Some(at))
    } else if at == steps {
        Ok(None)
    } else {
        Err(newer)
    }
}

/// The address `listen` names, if it may be listened on: an IP address and
/// a port, the address loopback unless an authenticator `guarded` the
/// server.
pub fn listen(listen: &str, guarded: bool) -> Result<SocketAddr, Refusal> {
    let Ok(address) = listen.parse::<SocketAddr>() else {
        return Err(Refusal::BadListen {
            listen: listen.to_owned(),
        });
    };
    if guarded || address.ip().is_loopback() {
        Ok(address)
    } else {
        Err(Refusal::NotLoopback {
            listen: listen.to_owned(),
        })
    }
}

/// The HTTP path of the command named by `names`, from the tool's first
/// subcommand down: `["db", "export"]` is `/db/export`.
pub fn path_of(names: &[&str]) -> String {
    let mut path = String::new();
    for name in names {
        path.push('/');
        path.push_str(name);
    }
    path
}

/// Whether `method` and `path` name one of the tool's command `paths`.
pub fn route(method: &str, path: &str, paths: &[String]) -> Result<(), Refusal> {
    if method == METHOD {
        for known in paths {
            if known == path {
                return Ok(());
            }
        }
    }
    Err(Refusal::UnknownPath {
        method: method.to_owned(),
        path: path.to_owned(),
    })
}

/// The path a load balancer asks whether the server is alive: `GET`, never
/// authenticated, 200 while the process serves.
pub const HEALTHZ: &str = "/healthz";

/// The path a load balancer asks whether the server takes requests: `GET`,
/// never authenticated, 200 while it is not draining and its store answers,
/// else `not_ready` (503).
pub const READYZ: &str = "/readyz";

/// The header a server reads a request's id from, and answers it in.
pub const REQUEST_ID: &str = "X-Request-Id";

/// The header a proxy adds the address it was called from to.
pub const FORWARDED_FOR: &str = "X-Forwarded-For";

/// The most bytes a request's id may be, given in [`REQUEST_ID`].
pub const REQUEST_ID_MAX: usize = 128;

/// An IP network, such as `10.0.0.0/8`: a server's trusted proxies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    address: IpAddr,
    prefix: usize,
}

impl Network {
    /// The network `given` names, in CIDR notation, or one address, which
    /// is a network of it alone: `bad_proxy` otherwise.
    pub fn parse(given: &str) -> Result<Network, Refusal> {
        let bad = || Refusal::BadProxy {
            given: given.to_owned(),
        };
        let (address, prefix) = match given.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (given, None),
        };
        let Ok(address) = address.parse::<IpAddr>() else {
            return Err(bad());
        };
        let most = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => most,
            Some(prefix) => match prefix.parse::<usize>() {
                Ok(prefix) if prefix <= most => prefix,
                _ => return Err(bad()),
            },
        };
        Ok(Network { address, prefix })
    }

    /// Whether `address` is in it; a v4-mapped v6 address is its v4 one.
    pub fn contains(&self, address: IpAddr) -> bool {
        // The bits in which they differ start after the prefix.
        let differ = match (self.address, address.to_canonical()) {
            (IpAddr::V4(network), IpAddr::V4(address)) => {
                (u32::from(network) ^ u32::from(address)).leading_zeros()
            }
            (IpAddr::V6(network), IpAddr::V6(address)) => {
                (u128::from(network) ^ u128::from(address)).leading_zeros()
            }
            _ => return false,
        };
        differ as usize >= self.prefix
    }
}

/// The address of the client of a request that came from `peer`, its
/// `X-Forwarded-For` `forwarded` (each header's addresses, joined by
/// commas): `peer`, unless it is one of the `trusted` proxies; then each
/// address from the right, while it is a trusted proxy's, and the first that
/// is not is the client. A hop that is not an address ends the walk at the
/// last address read: what a client writes before the first proxy is never
/// believed.
pub fn client_ip(peer: IpAddr, forwarded: Option<&str>, trusted: &[Network]) -> IpAddr {
    let is_trusted = |address: IpAddr| trusted.iter().any(|network| network.contains(address));
    let mut hops = forwarded.unwrap_or_default().rsplit(',');
    let mut client = peer;
    while is_trusted(client) {
        match hops.next().map(|hop| hop.trim().parse::<IpAddr>()) {
            Some(Ok(address)) => client = address,
            _ => break,
        }
    }
    client
}

/// The id a request gave in [`REQUEST_ID`], if a server may keep it: 1 to
/// [`REQUEST_ID_MAX`] printable ASCII bytes, no space, so it is one token
/// of a log line. A server makes one up for a request that gave none.
pub fn request_id(given: Option<&str>) -> Option<&str> {
    let given = given?;
    let printable = given.bytes().all(|byte| byte.is_ascii_graphic());
    if !given.is_empty() && given.len() <= REQUEST_ID_MAX && printable {
        Some(given)
    } else {
        None
    }
}

/// One item of `<name> help api`:the command's method and `path`, whether
/// it is a `stream`, then its `line`, the first line of its help.
pub fn api_item(path: &str, line: &str, stream: bool) -> String {
    let kind = if stream { ", a stream" } else { "" };
    format!("- `{METHOD} {path}`{kind}: {line}\n")
}

/// The content type of a file named `name`, as its extension says: the
/// kinds a command is sent most, else [`OCTETS`]. A file read here and the
/// same file sent by the tool's client are given the same.
pub fn content_type_of(name: &str) -> &'static str {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return OCTETS;
    };
    match extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "txt" => "text/plain",
        "csv" => "text/csv",
        _ => OCTETS,
    }
}

/// A job's status. A job's row holds every one but `Lost`, which is a
/// running job whose runner's lease has passed: no command has to be running
/// to notice it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Waiting for a runner: the cap was full, or its runner has not
    /// started yet.
    Queued,
    /// Its runner beats its lease.
    Running,
    /// Its runner stopped beating its lease before it ended.
    Lost,
    /// It answered, exit 0.
    Done,
    /// It answered a refusal.
    Failed,
    /// It was cancelled.
    Cancelled,
}

impl Status {
    /// Its name, as its row and every answer hold it.
    pub fn name(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Running => "running",
            Status::Lost => "lost",
            Status::Done => "done",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
        }
    }

    /// The status named `name`, if it is one.
    pub fn named(name: &str) -> Option<Status> {
        match name {
            "queued" => Some(Status::Queued),
            "running" => Some(Status::Running),
            "lost" => Some(Status::Lost),
            "done" => Some(Status::Done),
            "failed" => Some(Status::Failed),
            "cancelled" => Some(Status::Cancelled),
            _ => None,
        }
    }

    /// Whether the job has its final answer.
    pub fn ended(self) -> bool {
        matches!(self, Status::Done | Status::Failed | Status::Cancelled)
    }

    /// What the job is at `now`, its row holding this status and its lease
    /// until `lease_until`, both in milliseconds since the epoch: a running
    /// job past its lease is lost.
    pub fn at(self, lease_until: i64, now: i64) -> Status {
        if self == Status::Running && lease_until < now {
            Status::Lost
        } else {
            self
        }
    }

    /// The status a job that answered with exit code `exit_code` ends in.
    pub fn of_exit(exit_code: u8) -> Status {
        if exit_code == 0 {
            Status::Done
        } else {
            Status::Failed
        }
    }
}

/// How long a runner's lease lasts when nothing sets it, in milliseconds.
pub const LEASE_MS: i64 = 10_000;

/// The lease `given` in `<NAME>_JOB_LEASE_MS`, or [`LEASE_MS`] when unset.
pub fn lease_ms(given: Option<&str>) -> Result<i64, Refusal> {
    let Some(given) = given else {
        return Ok(LEASE_MS);
    };
    match given.parse::<i64>() {
        Ok(lease) if lease > 0 => Ok(lease),
        _ => Err(Refusal::BadLease {
            given: given.to_owned(),
        }),
    }
}

/// How often a runner beats a lease of `lease` milliseconds: three times in
/// each, so one late beat does not lose the job.
#[flux_rs::sig(fn(lease: i64) -> i64{v: 1 <= v && (lease > 3 => 3 * v <= lease)})]
pub fn beat_ms(lease: i64) -> i64 {
    if lease > 3 { lease / 3 } else { 1 }
}

/// The number of jobs that may run at once, `given` by a flag or
/// `<NAME>_JOBS`.
#[flux_rs::sig(fn(&str) -> Result<usize{v: v > 0}, Refusal>)]
pub fn cap(given: &str) -> Result<usize, Refusal> {
    match given.parse::<usize>() {
        Ok(cap) if cap > 0 => Ok(cap),
        _ => Err(Refusal::BadCap {
            given: given.to_owned(),
        }),
    }
}

/// The cap when none was ever set: half of `cores`, at least one.
#[flux_rs::sig(fn(cores: usize) -> usize{v: 1 <= v && (cores > 1 => 2 * v <= cores)})]
pub fn default_cap(cores: usize) -> usize {
    if cores > 1 { cores / 2 } else { 1 }
}

/// Whether one more job may start while `running` run, at most `cap` at
/// once.
#[flux_rs::sig(fn(running: usize, cap: usize) -> bool[running < cap])]
pub fn may_start(running: usize, cap: usize) -> bool {
    running < cap
}

/// The job a runner takes, of `jobs`, each not yet ended as `(id, status)`
/// at now, oldest first: `wanted`, the one it was started for, if it may be
/// taken, else the oldest that may; none while the running ones fill `cap`.
/// A job may be taken while it is queued, or lost: its runner was killed,
/// and the one that takes it runs it on from its last checkpoint. A lost
/// job is no runner's, so it does not count against the cap.
pub fn job_to_take(wanted: Option<i64>, jobs: &[(i64, Status)], cap: usize) -> Option<i64> {
    let mut running: usize = 0;
    let mut oldest = None;
    let mut wanted_found = false;
    for &(id, status) in jobs {
        match status {
            Status::Running => running = running.saturating_add(1),
            Status::Queued | Status::Lost => {
                wanted_found = wanted_found || wanted == Some(id);
                oldest = oldest.or(Some(id));
            }
            Status::Done | Status::Failed | Status::Cancelled => {}
        }
    }
    if !may_start(running, cap) {
        None
    } else if wanted_found {
        wanted
    } else {
        oldest
    }
}

/// What `job cancel` does to job `job` at `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancel {
    /// It ends cancelled now: nothing runs it.
    Now,
    /// Its runner is asked to stop, and ends it cancelled at its next step.
    Ask,
    /// It already is: nothing changes.
    Already,
}

/// What `job cancel` does to job `job`, which is at `status`.
pub fn cancel(job: &str, status: Status) -> Result<Cancel, Refusal> {
    match status {
        Status::Queued | Status::Lost => Ok(Cancel::Now),
        Status::Running => Ok(Cancel::Ask),
        Status::Cancelled => Ok(Cancel::Already),
        Status::Done | Status::Failed => Err(Refusal::JobEnded {
            job: job.to_owned(),
            status: status.name().to_owned(),
        }),
    }
}

/// Why a cancel that changed a job cannot be undone, as its answer's
/// `irreversible` says (`agent-cli help state`).
pub const CANCEL_IRREVERSIBLE: &str =
    "a cancelled job never runs again: run its command again, as a new job";

/// Why a resume cannot be undone, as its answer's `irreversible` says.
pub const RESUME_IRREVERSIBLE: &str = "a resumed job runs on from its checkpoint: `job cancel` stops it, but does not make it lost again";

/// Whether job `job`, at `status`, may be resumed: only a lost one.
pub fn resume(job: &str, status: Status) -> Result<(), Refusal> {
    if status == Status::Lost {
        Ok(())
    } else {
        Err(Refusal::NotLost {
            job: job.to_owned(),
            status: status.name().to_owned(),
        })
    }
}

/// Whether a wait on job `job`, now at `status`, has its answer: `true`
/// once it ended, `false` while it may still end. A lost job will not end
/// until it is resumed.
pub fn waited(job: &str, status: Status) -> Result<bool, Refusal> {
    if status == Status::Lost {
        Err(Refusal::JobLost {
            job: job.to_owned(),
        })
    } else {
        Ok(status.ended())
    }
}

/// What a runner does at a step of a job, from what the store holds of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replay<'a> {
    /// Run it.
    Run,
    /// It ran: its output, as JSON.
    Ran(&'a str),
}

/// What the runner of job `job` does at step `step`, the store holding
/// `recorded` of it: no row, so it runs; its output, so it answers that
/// again and does not run; or a row that only says it began, which only a
/// step that cannot be repeated writes, so the job fails there
/// (`lost_unrepeatable`).
pub fn replay<'a>(
    job: &str,
    step: u32,
    recorded: Option<Option<&'a str>>,
) -> Result<Replay<'a>, Refusal> {
    match recorded {
        None => Ok(Replay::Run),
        Some(Some(output)) => Ok(Replay::Ran(output)),
        Some(None) => Err(Refusal::LostUnrepeatable {
            job: job.to_owned(),
            step,
        }),
    }
}

/// Whether an answer another command printed, naming `kind` (none when it
/// names none) at format `version` (its JSON, `none` when it names none), is
/// the answer `known` at `known_version`, the one a command reads.
pub fn admit(
    kind: Option<&str>,
    version: &str,
    known: &str,
    known_version: u32,
) -> Result<(), Refusal> {
    let Some(kind) = kind.filter(|kind| *kind == known) else {
        return Err(Refusal::UnknownKind {
            kind: kind.unwrap_or("kindless").to_owned(),
            known: known.to_owned(),
        });
    };
    if version == known_version.to_string() {
        Ok(())
    } else {
        Err(Refusal::UnknownVersion {
            kind: kind.to_owned(),
            version: version.to_owned(),
            known: known_version,
        })
    }
}
