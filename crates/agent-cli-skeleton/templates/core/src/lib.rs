//! What `{{name}}` decides: each command as data (a `Request`), what it
//! answers (an `Answer`) and why it refuses (a `Refusal`). Pure: no I/O;
//! Flux checks every function, none trusted or ignored.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

// {{#db}}
use agent_cli_runtime::input::{Format, Stamped};
// {{/db}}
// {{#jobs}}
use agent_cli_runtime::jobs::{JobCommand, Reply, Wait};
// {{/jobs}}
// {{#db|serve|stream}}
use agent_cli_runtime::{Outcome, Refused};
// {{/db|serve|stream}}
use serde::{Deserialize, Serialize};

/// The binary's name, as its messages write it.
pub const BINARY: &str = "{{name}}";

agent_help::binary!(BINARY);
// {{#serve}}

/// The environment variable that names the server, as `--server` does.
pub const SERVER: &str = "{{env}}SERVER";
// {{/serve}}
// {{#db}}

/// The store's schema, as its migration steps: step `n` takes it from
/// version `n - 1` to `n`. Only ever appended: a store past a step never
/// runs it again.
pub const STEPS: &[&str] =
    &["CREATE TABLE entry (id INTEGER PRIMARY KEY, text TEXT NOT NULL UNIQUE)"];
// {{/db}}

/// A command, as data: what the binary parsed, and the body of its HTTP call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// `{{name}} doctor`.
    Doctor,
    // {{#db}}
    /// `{{name}} db export`.
    DbExport,
    /// `{{name}} add <text>`: a write, only decided with `--dry-run`.
    Add { text: String, dry_run: bool },
    /// `{{name}} get <answer>`: the entry `add` answered.
    Get { id: i64 },
    // {{/db}}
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
}

/// What a command answers: the one JSON object it prints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    /// `doctor`'s answer: each finding with its fix.
    Doctor { findings: Vec<Finding> },
    // {{#db}}
    /// `db export`'s answer: the store's version and each table's rows.
    Exported {
        version: serde_json::Value,
        tables: serde_json::Value,
    },
    /// `add`'s answer, with its kind and version: another command reads it.
    Added(Stamped<Added>),
    /// `get`'s answer: the entry, its text none when it is not there.
    Entry { id: i64, text: Option<String> },
    // {{/db}}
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
    // {{#db|serve|stream}}
    /// A command the runtime refused, its codes those of the runtime's table.
    Runtime(Refused),
    // {{/db|serve|stream}}
    // {{#jobs}}
    /// A job command's own answer: a job's state, every job, or the jobs a
    /// runner ran.
    Job(Reply),
    // {{/jobs}}
}

// {{#db}}
/// `add`'s answer: the entry's id, and whether the store changed (or, with
/// `--dry-run`, would). `get` reads it (`agent-cli help compose`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Added {
    pub id: i64,
    pub changed: bool,
}

impl Format for Added {
    const KIND: &'static str = "{{name}}.added";
    const VERSION: u32 = 1;
}

// {{/db}}
/// What `doctor` found, and the line that fixes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub finding: String,
    pub fix: String,
}

/// One reason a command was refused: its code, what happened, its fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub code: Refusal,
    pub message: String,
    pub fix: String,
}

/// Why `{{name}}` refused a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The arguments do not parse: the message names what is wrong, and the command's `--help` says what it takes.
    Usage,
    // {{#serve}}
    /// The client build has no `handle` of its own, and no server was named: give `--server <url>` or set `{{env}}SERVER`.
    NoServer,
    // {{/serve}}
}

impl Refusal {
    /// The exit code a command refused for this reason exits with.
    pub fn exit_code(self) -> ExitCode {
        match self {
            Refusal::Usage => ExitCode::new(2),
            // {{#serve}}
            Refusal::NoServer => ExitCode::new(2),
            // {{/serve}}
        }
    }
    // {{#db|serve|stream}}

    /// The HTTP status a server answers a command refused for this reason
    /// with.
    pub fn http_status(self) -> u16 {
        // Each is the caller's to fix.
        400
    }
    // {{/db|serve|stream}}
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
    // {{#db|serve|stream}}

    /// The exit code another crate answered, such as the runtime's: past
    /// 125 it is 125.
    pub fn bounded(code: u8) -> ExitCode {
        if code <= 125 {
            ExitCode::new(code)
        } else {
            ExitCode::new(125)
        }
    }
    // {{/db|serve|stream}}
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
    // {{#db}}

    /// What `add` answers, decided from what the store holds: the id of the
    /// entry with its text, `existing`, else the id it would get, `next`,
    /// and whether the store changes. A write and its dry run answer it
    /// alike.
    pub fn added(existing: Option<i64>, next: i64) -> Answer {
        let added = match existing {
            Some(id) => Added { id, changed: false },
            None => Added {
                id: next,
                changed: true,
            },
        };
        Answer::Added(Stamped(added))
    }
    // {{/db}}

    /// The exit code: derived here, so a local run and a remote call exit
    /// the same.
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Answer::Refused { faults, .. } => match faults.first() {
                Some(fault) => fault.code.exit_code(),
                None => ExitCode::new(1),
            },
            // {{#db|serve|stream}}
            Answer::Runtime(refused) => ExitCode::bounded(refused.exit_code()),
            // {{/db|serve|stream}}
            // {{#jobs}}
            Answer::Job(reply) => ExitCode::bounded(reply.exit_code()),
            // {{/jobs}}
            _ => ExitCode::ANSWERED,
        }
    }
}
// {{#db|serve|stream}}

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
// {{/db|serve|stream}}
// {{#jobs}}

impl From<Reply> for Answer {
    fn from(reply: Reply) -> Answer {
        Answer::Job(reply)
    }
}
// {{/jobs}}
