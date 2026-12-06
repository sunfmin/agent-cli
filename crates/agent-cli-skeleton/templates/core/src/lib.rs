//! What `{{name}}` decides: each command as data (a `Request`), what it
//! answers (an `Answer`) and why it refuses (a `Refusal`). Pure: no I/O;
//! Flux checks every function, none trusted or ignored.
// {{#serve}}
//! Only each type's JSON Schema, for `help openapi`, is derived where Flux
//! does not look: `schemars` unwraps a JSON literal Flux cannot prove, and
//! `verify.sh --gate` refuses any other code behind `not(flux)`.
// {{/serve}}

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

// {{#db|postgres}}
use agent_cli_runtime::Undo;
use agent_cli_runtime::changes::{self, ChangesCommand};
use agent_cli_runtime::input::{Format, Stamped};
// {{/db|postgres}}
// {{#jobs}}
use agent_cli_runtime::jobs::{JobCommand, Reply, Wait};
// {{/jobs}}
// {{#operators}}
use agent_cli_runtime::operator::{self, Confirm, Needs, Operated, OperatorCommand, ROLES};
// {{/operators}}
// {{#session}}
use agent_cli_runtime::session::{self, SessionCommand};
// {{/session}}
// {{#support}}
use agent_cli_runtime::support::{self, SupportRequest};
// {{/support}}
// {{#db|postgres|serve|stream}}
use agent_cli_runtime::{Outcome, Refused};
// {{/db|postgres|serve|stream}}
use serde::{Deserialize, Serialize};

/// The binary's name, as its messages write it.
pub const BINARY: &str = "{{name}}";

agent_help::binary!(BINARY);
// {{#serve}}

/// The environment variable that names the server, as `--server` does.
pub const SERVER: &str = "{{env}}SERVER";
// {{/serve}}
// {{#session}}

/// The environment variable that holds the access token a client sends, as
/// `--token` does.
pub const TOKEN: &str = "{{env}}TOKEN";
// {{/session}}
// {{#session|operators}}

/// The paths a guarded server opens to anyone, without a credential: its
/// authenticator's, and `help openapi`'s. None yet; a health check or the
/// tool's own login is listed here.
pub const OPEN: &[&str] = &[];
// {{/session|operators}}
// {{#support}}

/// The most feedback takes, which the binary reads its files with and the
/// server holds it to: the runtime's limits, which a tool may lower
/// (`agent-cli help support`).
pub const SUPPORT: support::Limits = support::LIMITS;
// {{/support}}
// {{#db|postgres}}

/// The store's schema, as its migration steps: step `n` takes it from
/// version `n - 1` to `n`. Only ever appended: a store past a step never
/// runs it again.
// {{#db}}
pub const STEPS: &[&str] = &[
    // The pattern's table.
    "CREATE TABLE entry (id INTEGER PRIMARY KEY, text TEXT NOT NULL UNIQUE)",
    // {{#support}}
    // The queue of support's replies to push, which the service's `Push`
    // writes in each reply's transaction.
    "CREATE TABLE push (id INTEGER PRIMARY KEY, user_id TEXT NOT NULL, message INTEGER NOT NULL, text TEXT NOT NULL)",
    // {{/support}}
];
// {{/db}}
// {{#postgres}}
pub const STEPS: &[&str] = &[
    // The pattern's table.
    "CREATE TABLE entry (id bigint PRIMARY KEY, text text NOT NULL UNIQUE)",
    // {{#support}}
    // The queue of support's replies to push, which the service's `Push`
    // writes in each reply's transaction.
    "CREATE TABLE push (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, user_id text NOT NULL, message bigint NOT NULL, text text NOT NULL)",
    // {{/support}}
];
// {{/postgres}}
// {{/db|postgres}}

/// A command, as data: what the binary parsed, and the body of its HTTP call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// `{{name}} doctor`.
    Doctor,
    // {{#db|postgres}}
    /// `{{name}} db export`.
    DbExport,
    /// `{{name}} add <text>`: a write, only decided with `--dry-run`; `id`,
    /// the id it takes, given by `remove`'s undo.
    Add {
        text: String,
        id: Option<i64>,
        dry_run: bool,
    },
    /// `{{name}} remove <id>`: `add`'s undo, a write.
    Remove { id: i64, dry_run: bool },
    /// `{{name}} get <answer>`: the entry `add` answered.
    Get { id: i64 },
    /// `{{name}} changes`: a stream, its events the changes `--follow`
    /// follows.
    Changes(ChangesCommand),
    // {{/db|postgres}}
    // {{#jobs}}
    /// `{{name}} fill`: a job.
    Fill { wait: Wait },
    /// `{{name}} job <verb>`.
    Job(JobCommand),
    // {{/jobs}}
    // {{#stream}}
    /// `{{name}} count`: a stream.
    Count { every: u64 },
    // {{/stream}}
    // {{#session}}
    /// `{{name}} login --user <id>`: issues `user` a session.
    Login { user: String },
    /// `{{name}} session <verb>`.
    Session(SessionCommand),
    /// `{{name}} whoami`: who calls.
    Whoami,
    // {{/session}}
    // {{#operators}}
    /// `{{name}} purge <id>`: removes an entry for good, irreversible, so
    /// planned first; `confirm`, the plan it runs.
    Purge {
        id: i64,
        #[serde(flatten)]
        confirm: Confirm,
    },
    /// `{{name}} operator <verb>`.
    Operator(OperatorCommand),
    // {{/operators}}
    // {{#support}}
    /// `{{name}} support <verb>`.
    Support(SupportRequest),
    // {{/support}}
}
// {{#operators}}

/// What each command needs of its caller: the least role that may call
/// it, and whether it reads, writes or writes for good. A server checks it
/// before `handle` runs, and audits every write.
impl Operated for Request {
    fn needs(&self) -> Needs {
        let [reader, support, admin] = ROLES;
        match self {
            Request::Doctor | Request::DbExport | Request::Get { .. } | Request::Changes(_) => {
                Needs::read(reader)
            }
            Request::Add { .. } | Request::Remove { .. } => Needs::write(support),
            Request::Purge { .. } => Needs::irreversible(admin),
            // {{#jobs}}
            Request::Fill { .. } => Needs::write(support),
            Request::Job(JobCommand::Cancel { .. } | JobCommand::Resume { .. }) => {
                Needs::write(support)
            }
            Request::Job(_) => Needs::read(reader),
            // {{/jobs}}
            // {{#stream}}
            Request::Count { .. } => Needs::read(reader),
            // {{/stream}}
            // {{#session}}
            Request::Login { .. } => Needs::write(admin),
            Request::Session(SessionCommand::Revoke { .. }) => Needs::write(reader),
            // A refresh and a logout carry a refresh token, which an audit
            // row would keep: the audit does not take them.
            Request::Session(_) | Request::Whoami => Needs::read(reader),
            // {{/session}}
            Request::Operator(command) => command.needs(),
            // {{#support}}
            Request::Support(request) => request.needs(),
            // {{/support}}
        }
    }

    fn confirm(&mut self) -> Option<String> {
        match self {
            Request::Purge { confirm, .. } => confirm.take(),
            Request::Operator(command) => command.confirm(),
            // {{#support}}
            Request::Support(request) => request.confirm(),
            // {{/support}}
            _ => None,
        }
    }
}
// {{/operators}}
// {{#session}}

/// Who calls a command, as `handle` takes it beside the `Request`: it
/// decides from it what the caller may do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Caller {
    /// A command run in this process: the machine's operator.
    Operator,
    /// A caller of a served command open to anyone, unauthenticated.
    Anyone,
    /// A user, by the id its session was issued to.
    User(String),
}
// {{/session}}

/// What a command answers: the one JSON object it prints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
#[serde(untagged)]
pub enum Answer {
    /// `doctor`'s answer: each finding with its fix.
    Doctor { findings: Vec<Finding> },
    // {{#operators}}
    /// An `operator` command's answer, and an irreversible command's plan:
    /// ahead of any variant that would read its JSON.
    Operator(operator::Reply),
    // {{#support}}
    /// A `support` command's answer, ahead of any variant that would read
    /// its JSON.
    Support(support::Reply),
    // {{/support}}
    /// `purge`'s answer, and its plan: the entry it removed for good, or
    /// would, and why it cannot be undone.
    Purged {
        purged: i64,
        changed: bool,
        #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
        undo: Undo,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        irreversible: Option<String>,
    },
    // {{/operators}}
    // {{#db|postgres}}
    /// `db export`'s answer: the store's version, each table's rows, and the
    /// cursor of its changes, read with them.
    Exported {
        version: serde_json::Value,
        tables: serde_json::Value,
        cursor: String,
    },
    /// `changes`'s answer: the changes after its cursor, and the next one.
    Changes(changes::Page),
    /// `add`'s answer, with its kind and version: another command reads it.
    Added(Stamped<Added>),
    /// `remove`'s answer, of `add`'s shape, unstamped.
    Removed(Added),
    /// `get`'s answer: the entry, its text none when it is not there, and the
    /// cursor of the store's changes, read with it.
    Entry {
        id: i64,
        text: Option<String>,
        cursor: String,
    },
    // {{/db|postgres}}
    // {{#jobs}}
    /// `fill`'s answer: the id of the entry each step added.
    Filled { filled: Vec<i64> },
    // {{/jobs}}
    // {{#stream}}
    /// `count`'s answer: how many lines and bytes it read.
    Counted { lines: u64, bytes: u64 },
    // {{/stream}}
    // {{#serve}}
    // {{^jobs}}
    /// `serve`'s first line: where it listens.
    Serving { serving: String },
    // {{/jobs}}
    // {{#jobs}}
    /// `serve`'s first line: where it listens, and the lost jobs it resumed.
    Serving {
        serving: String,
        resumed: Vec<String>,
    },
    // {{/jobs}}
    // {{/serve}}
    /// A refused command: what went wrong, every fault at once.
    Refused { error: String, faults: Vec<Fault> },
    // {{#db|postgres|serve|stream}}
    /// A command the runtime refused, its codes those of the runtime's table.
    Runtime(Refused),
    // {{/db|postgres|serve|stream}}
    // {{#jobs}}
    /// A job command's own answer: a job's state, every job, or the jobs a
    /// runner ran.
    Job(Reply),
    // {{/jobs}}
    // {{#session}}
    /// `login`'s and a session command's answer: a session issued, or
    /// sessions ended.
    Session(session::Reply),
    /// `whoami`'s answer: who called.
    Whoami { whoami: Caller },
    // {{/session}}
}

// {{#db|postgres}}
/// `add`'s answer: the entry's id, whether the store changed (or, with
/// `--dry-run`, would), and, when it did, its undo (`agent-cli help
/// state`). `get` reads it (`agent-cli help compose`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
#[serde(deny_unknown_fields)]
pub struct Added {
    pub id: i64,
    pub changed: bool,
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
}

impl Format for Added {
    const KIND: &'static str = "{{name}}.added";
    const VERSION: u32 = 1;
}

/// An entry, as a change holds it, before and after (`{{name}} changes`):
/// a field of it that holds personal information is marked so in its JSON
/// Schema, and a change keeps it masked (`agent-cli help operators`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
pub struct Entry {
    pub id: i64,
    pub text: String,
}

impl Entry {
    /// The kind of thing an entry is, as its changes name it.
    pub const KIND: &'static str = "entry";

    /// Entry `id`, with `text`.
    pub fn new(id: i64, text: &str) -> Entry {
        Entry {
            id,
            text: text.to_owned(),
        }
    }
}

// {{/db|postgres}}
/// What `doctor` found, and the line that fixes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
pub struct Finding {
    pub finding: String,
    pub fix: String,
}

/// One reason a command was refused: its code, what happened, its fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
pub struct Fault {
    pub code: Refusal,
    pub message: String,
    pub fix: String,
}

/// Why `{{name}}` refused a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
// {{#serve}}
#[cfg_attr(not(flux), derive(schemars::JsonSchema))]
// {{/serve}}
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The arguments do not parse: the message names what is wrong, and the command's `--help` says what it takes.
    Usage,
    // {{#serve}}
    /// The client build has no `handle` of its own, and no server was named: give `--server <url>` or set `{{env}}SERVER`.
    NoServer,
    // {{/serve}}
    // {{#db|postgres}}
    /// Another entry has the id `add --id` asked for: the entry was added again under another id since it was removed, or another took its place. `{{name}} db export` shows which; remove that one first, or add without `--id`.
    IdTaken,
    // {{/db|postgres}}
}

impl Refusal {
    /// The exit code a command refused for this reason exits with.
    pub fn exit_code(self) -> ExitCode {
        match self {
            Refusal::Usage => ExitCode::new(2),
            // {{#serve}}
            Refusal::NoServer => ExitCode::new(2),
            // {{/serve}}
            // {{#db|postgres}}
            Refusal::IdTaken => ExitCode::new(1),
            // {{/db|postgres}}
        }
    }
    // {{#db|postgres|serve|stream}}

    /// The HTTP status a server answers a command refused for this reason
    /// with.
    pub fn http_status(self) -> u16 {
        // Each is the caller's to fix.
        400
    }
    // {{/db|postgres|serve|stream}}
}

/// An exit code: 0 for an answer, 1 to 125 for a refusal, so it never
/// reads as a signal or a shell's own code.
#[flux_rs::refined_by(code: int)]
#[flux_rs::invariant(code <= 125)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitCode {
    #[field(u8[code])]
    code: u8,
}

impl ExitCode {
    /// What every answer that is not a refusal exits with.
    pub const ANSWERED: ExitCode = ExitCode { code: 0 };

    /// The only way to make an exit code: Flux refuses one past 125.
    #[flux_rs::sig(fn(code: u8{code <= 125}) -> ExitCode[code])]
    pub const fn new(code: u8) -> ExitCode {
        ExitCode { code }
    }

    /// The code, for the process to exit with.
    pub fn get(self) -> u8 {
        self.code
    }
    // {{#db|postgres|serve|stream}}

    /// The exit code another crate answered, such as the runtime's: past
    /// 125 it is 125.
    pub fn bounded(code: u8) -> ExitCode {
        if code <= 125 {
            ExitCode::new(code)
        } else {
            ExitCode::new(125)
        }
    }
    // {{/db|postgres|serve|stream}}
}

impl Answer {
    /// The answer when the arguments did not parse: `message` says why.
    pub fn usage(message: String) -> Answer {
        let fault = Fault {
            code: Refusal::Usage,
            message,
            fix: format!("run `{BINARY} --help`, then the command with what it takes"),
        };
        Answer::refused(vec![fault])
    }
    // {{#serve}}

    /// The client build's answer when no server is named: it has no
    /// `handle` of its own.
    pub fn no_server() -> Answer {
        let fault = Fault {
            code: Refusal::NoServer,
            message: String::from("this build has no handle of its own, and no server is named"),
            fix: format!("give --server <url>, or set {SERVER}"),
        };
        Answer::refused(vec![fault])
    }
    // {{/serve}}

    /// A refusal naming every fault at once.
    pub fn refused(faults: Vec<Fault>) -> Answer {
        let error = match (faults.len(), faults.first()) {
            (1, Some(fault)) => fault.message.clone(),
            _ => String::from("the command was refused: see each fault"),
        };
        Answer::Refused { error, faults }
    }
    // {{#db|postgres}}

    /// What `add` answers, decided from what the store holds: the id of the
    /// entry with its text, `existing`; else the id it takes, `wanted`
    /// (`--id`) or the store's `next`, refused when another entry has it,
    /// `taken`. Its undo removes the entry it adds. A write and its dry run
    /// answer it alike.
    pub fn added(existing: Option<i64>, next: i64, wanted: Option<i64>, taken: bool) -> Answer {
        let added = match (existing, wanted) {
            (Some(id), _) => Added {
                id,
                changed: false,
                undo: Undo::Unchanged,
            },
            (None, Some(id)) if taken => return Answer::id_taken(id),
            (None, wanted) => {
                let id = wanted.unwrap_or(next);
                Added {
                    id,
                    changed: true,
                    undo: Undo::Lines(vec![format!("{BINARY} remove {id}")]),
                }
            }
        };
        Answer::Added(Stamped(added))
    }

    /// What `remove` answers, decided from what the store holds of entry
    /// `id`: its `text`, none when it is not there. Its undo adds the entry
    /// back, its id and text as they were. A write and its dry run answer it
    /// alike.
    pub fn removed(id: i64, text: Option<&str>) -> Answer {
        let undo = match text {
            Some(text) => Undo::Lines(vec![format!("{BINARY} add --id {id} -- {}", quoted(text))]),
            None => Undo::Unchanged,
        };
        let changed = text.is_some();
        Answer::Removed(Added { id, changed, undo })
    }
    // {{#operators}}

    /// What `purge` answers of entry `id`, decided from whether it was
    /// there, `changed`: a plan and its run answer it alike, so the plan's
    /// confirm runs what the operator read.
    pub fn purged(id: i64, changed: bool) -> Answer {
        let (undo, irreversible) = if changed {
            let why = format!("a purged entry is gone: `{BINARY} add` adds it again");
            (Undo::Irreversible, Some(why))
        } else {
            (Undo::Unchanged, None)
        };
        Answer::Purged {
            purged: id,
            changed,
            undo,
            irreversible,
        }
    }
    // {{/operators}}

    /// The answer when `add --id` asks for `id`, which another entry has.
    fn id_taken(id: i64) -> Answer {
        let fault = Fault {
            code: Refusal::IdTaken,
            message: format!("entry {id} is another entry's"),
            fix: format!(
                "run `{BINARY} db export` to see it; remove it first, or add without --id"
            ),
        };
        Answer::refused(vec![fault])
    }
    // {{/db|postgres}}

    /// The exit code: derived here, so a local run and a remote call exit
    /// the same.
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Answer::Refused { faults, .. } => match faults.first() {
                Some(fault) => fault.code.exit_code(),
                None => ExitCode::new(1),
            },
            // {{#db|postgres|serve|stream}}
            Answer::Runtime(refused) => ExitCode::bounded(refused.exit_code()),
            // {{/db|postgres|serve|stream}}
            // {{#jobs}}
            Answer::Job(reply) => ExitCode::bounded(reply.exit_code()),
            // {{/jobs}}
            _ => ExitCode::ANSWERED,
        }
    }
}
// {{#db|postgres|serve|stream}}

/// What the runtime derives from an answer, derived here: a local run and a
/// served one exit the same.
impl Outcome for Answer {
    fn exit_code(&self) -> u8 {
        Answer::exit_code(self).get()
    }

    fn http_status(&self) -> u16 {
        match self {
            Answer::Refused { faults, .. } => match faults.first() {
                Some(fault) => fault.code.http_status(),
                None => 500,
            },
            Answer::Runtime(refused) => refused.http_status(),
            // {{#jobs}}
            Answer::Job(reply) => reply.http_status(),
            // {{/jobs}}
            _ => 200,
        }
    }
}

impl From<agent_cli_runtime::Refusal> for Answer {
    fn from(refusal: agent_cli_runtime::Refusal) -> Answer {
        Answer::Runtime(refusal.into())
    }
}

impl From<Refused> for Answer {
    fn from(refused: Refused) -> Answer {
        Answer::Runtime(refused)
    }
}
// {{/db|postgres|serve|stream}}
// {{#db|postgres}}

impl From<changes::Page> for Answer {
    fn from(page: changes::Page) -> Answer {
        Answer::Changes(page)
    }
}
// {{/db|postgres}}
// {{#jobs}}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Answer {
        Answer::Job(reply)
    }
}
// {{/jobs}}
// {{#operators}}

impl From<operator::Reply> for Answer {
    fn from(reply: operator::Reply) -> Answer {
        Answer::Operator(reply)
    }
}
// {{/operators}}
// {{#support}}

impl From<support::Reply> for Answer {
    fn from(reply: support::Reply) -> Answer {
        Answer::Support(reply)
    }
}
// {{/support}}
// {{#session}}

impl From<session::Reply> for Answer {
    fn from(reply: session::Reply) -> Answer {
        Answer::Session(reply)
    }
}
// {{/session}}
// {{#db|postgres}}

/// `text` as one word of a POSIX shell's command line: in single quotes,
/// each quote of its own written `'\''`.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}
// {{/db|postgres}}
