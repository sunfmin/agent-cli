//! A tool's operators (`agent-cli help operators`): the people, and the AI
//! they drive, who run its back office through its client. Each holds a
//! credential of their own with a role; each command declares the least
//! role it needs and whether it writes; every write is a row of an audit
//! that is only ever appended to; and an irreversible command answers its
//! plan first, and runs only when that plan's id is confirmed.
//!
//! The command, its answers, [`Operated`] and the client's [`headers`] need
//! no store: the feature `operator-command` builds them alone, for a client
//! build. [`Operators`] and [`Guard`] are the feature `operators`'s.

use clap::{Args, Subcommand};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::{Kind, Needs, ROLES};
use crate::{Outcome, Undo, env_name};

#[cfg(feature = "operators")]
mod guard;
#[cfg(feature = "operators")]
pub(crate) mod sql;
#[cfg(feature = "operators")]
pub use crate::personal::redact;
#[cfg(feature = "operators")]
pub use guard::{Guard, Operators};
#[cfg(all(feature = "operators", feature = "postgres"))]
pub(crate) use sql::POSTGRES_STEPS;
#[cfg(all(feature = "operators", feature = "db"))]
pub(crate) use sql::SQLITE_STEPS;
#[cfg(feature = "operators")]
pub(crate) use sql::VERSION;

#[cfg(all(feature = "operators", not(any(feature = "db", feature = "postgres"))))]
compile_error!(
    "operators are kept in the tool's store: take `db` or `postgres` beside `operators`"
);

/// The header that carries an operator's credential to a server.
pub const TOKEN_HEADER: &str = "X-Operator-Token";

/// The header that carries the id of the AI session that runs the command,
/// kept in its audit row.
pub const AI_SESSION_HEADER: &str = "X-AI-Session";

/// The header that names the AI model that drives the client, which a
/// server that lists the models it admits checks.
pub const AI_MODEL_HEADER: &str = "X-AI-Model";

/// The header that asks for the personal fields of the answer unmasked:
/// `true`. A server gives them only to a role that may reveal them, and
/// keeps the call in its audit.
pub const REVEAL_HEADER: &str = "X-Reveal";

/// Why an issued credential cannot be undone, as its answer's
/// `irreversible` says.
pub const ISSUED_IRREVERSIBLE: &str = "a credential is ended by `operator revoke`, which ends every credential of its operator: an undo line carries no secret";

/// Why revoked credentials cannot be undone, as its answer's
/// `irreversible` says.
pub const REVOKED_IRREVERSIBLE: &str =
    "a revoked credential is refused for good: its operator is issued a new one";

/// Who calls a command of a tool with operators: a server's [`Guard`]
/// answers it from the request's credential, and a local run is
/// [`Operators::local`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operator {
    /// The operator's name, as their credential was issued.
    pub name: String,
    /// Their role, one of the tool's.
    pub role: String,
    /// The AI session that runs the command for them, as its client said.
    pub ai_session: Option<String>,
    /// The AI model that drives their client, as it declared it.
    pub ai_model: Option<String>,
    /// Whether they asked for the answer's personal fields unmasked.
    pub reveal: bool,
}

/// Whether a command runs or only answers its plan, as a tool's `handle`
/// of a tool with operators takes it beside the `Request`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// It answers what it would do, as its `--dry-run` would, and changes
    /// nothing: an irreversible command's plan.
    Plan,
    /// It does it.
    Run,
}

/// What a tool's `Request` declares of each command, so that a server
/// checks it before the command runs: an exhaustive `match` of its
/// commands, each one's [`Needs`].
pub trait Operated {
    /// The least role that may call it, and whether it reads, writes or
    /// writes for good.
    fn needs(&self) -> Needs;

    /// Takes its `--confirm` out, leaving the request as it was planned:
    /// an irreversible command's [`Confirm`], none for any other.
    fn confirm(&mut self) -> Option<String>;
}

/// The needs of `request`, a body of a command of the tool whose `Request`
/// is `Q`, as `Q` declares them; none when it is not one. A guarded
/// [`crate::serve::Api`] names each command's role by it
/// ([`crate::serve::Scheme::Operator`]).
pub fn needs_of<Q: Operated + serde::de::DeserializeOwned>(request: &Value) -> Option<Needs> {
    Q::deserialize(request).ok().map(|request| request.needs())
}

/// `--confirm <plan-id>`, which an irreversible command takes: the tool
/// flattens it into the command (`#[command(flatten)] #[serde(flatten)]
/// confirm: Confirm`).
#[derive(Args, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Confirm {
    /// Runs the plan whose id the same command answered without it: the
    /// same operator, the same request, within its time, once. Without it,
    /// the command only answers its plan and its id.
    #[arg(long, value_name = "PLAN_ID")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
}

impl Confirm {
    /// The plan-id, taken out.
    pub fn take(&mut self) -> Option<String> {
        self.confirm.take()
    }
}

/// `--reveal`, which every command of a tool with operators takes: the
/// tool flattens it into its global arguments (`#[command(flatten)] reveal:
/// Reveal`), sends [`Reveal::header`] beside [`headers`], and sets
/// [`Operator::reveal`] of a local run from it.
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reveal {
    /// Answers the personal fields (phone numbers, emails, names, free
    /// text) whole instead of masked: only to a role that may reveal them,
    /// and each such call is a row of the audit.
    #[arg(long, global = true)]
    pub reveal: bool,
}

impl Reveal {
    /// The header that asks the server to reveal, when `--reveal` was given.
    pub fn header(self) -> Option<(&'static str, String)> {
        self.reveal.then(|| (REVEAL_HEADER, "true".to_owned()))
    }
}

/// The `operator` command of a tool with operators: the tool mounts it as
/// `#[command(subcommand)] Operator(OperatorCommand)` in its clap tree and
/// its `Request`, and answers it with [`Operators::answer`]. Every verb
/// needs the role `admin` (the tool's highest).
#[derive(Clone, Debug, PartialEq, Eq, Subcommand, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum OperatorCommand {
    /// Issues an operator a credential of a role: a write.
    ///
    /// It answers `{"operator", "role", "token", "expires", "changed": true,
    /// "undo": null, "irreversible"}`, `expires` in milliseconds since the
    /// epoch. The token is shown once: give it to the operator, who keeps it
    /// in their secrets as `<NAME>_OPERATOR_TOKEN`.
    #[command(verbatim_doc_comment)]
    Issue {
        /// The operator's name: one person each.
        #[arg(long)]
        operator: String,
        /// The role, one of the tool's roles (`reader`, `support`, `admin`
        /// unless it says).
        #[arg(long)]
        role: String,
        /// How many days the credential admits.
        #[arg(long, default_value_t = 30)]
        days: u32,
    },
    /// Revokes every credential of an operator: irreversible, so planned
    /// first.
    ///
    /// Without `--confirm` it answers its plan, `{"plan": {"revoked": <n>,
    /// …}, "plan_id", "plan_expires", "confirm"}`, and revokes nothing;
    /// with `--confirm <plan-id>` it revokes them, answering `{"revoked":
    /// <n>, "changed", "undo": null, "irreversible"}`.
    #[command(verbatim_doc_comment)]
    Revoke {
        /// The operator's name.
        #[arg(long)]
        operator: String,
        #[command(flatten)]
        #[serde(flatten)]
        confirm: Confirm,
    },
    /// Lists every credential: its operator, role, and when it was issued
    /// and expires, never its token.
    List,
    /// Answers the audit, newest first: one row per call of a write.
    Audit {
        /// Only the rows of this operator.
        #[arg(long)]
        operator: Option<String>,
        /// The most rows it answers.
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },
}

impl Operated for OperatorCommand {
    fn needs(&self) -> Needs {
        let admin = ROLES[2];
        match self {
            OperatorCommand::Issue { .. } => Needs::write(admin),
            OperatorCommand::Revoke { .. } => Needs::irreversible(admin),
            OperatorCommand::List | OperatorCommand::Audit { .. } => Needs::read(admin),
        }
    }

    fn confirm(&mut self) -> Option<String> {
        match self {
            OperatorCommand::Revoke { confirm, .. } => confirm.take(),
            _ => None,
        }
    }
}

/// A credential issued.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Issued {
    /// The operator it was issued to.
    pub operator: String,
    /// Their role.
    pub role: String,
    /// The credential, sent as `X-Operator-Token: <token>`; shown once: the
    /// audit keeps it `[redacted]`.
    #[schemars(extend("x-secret" = true))]
    pub token: String,
    /// When it stops admitting, in milliseconds since the epoch.
    pub expires: i64,
    /// Always true: a credential was issued.
    pub changed: bool,
    /// `null`: a credential is not undone, it is revoked.
    pub undo: Undo,
    /// Why it cannot be undone.
    pub irreversible: String,
}

/// What `operator revoke` answers, or plans.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revoked {
    /// How many live credentials it revoked, or would.
    pub revoked: u64,
    /// Whether it changed the store, or would.
    pub changed: bool,
    /// `null` when it changed something.
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
    /// Why it cannot be undone, when it changed something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irreversible: Option<String>,
}

/// One credential, as `operator list` answers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Held {
    /// The operator.
    pub operator: String,
    /// Their role.
    pub role: String,
    /// When it was issued, in milliseconds since the epoch.
    pub issued: i64,
    /// When it stops admitting.
    pub expires: i64,
    /// Whether it was revoked.
    pub revoked: bool,
}

/// What `operator list` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    /// Every credential, by operator, then when it was issued.
    pub credentials: Vec<Held>,
}

/// One row of the audit: one call of a write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// When it was answered, in milliseconds since the epoch.
    pub at: i64,
    /// The operator who called it.
    pub who: String,
    /// Their role then.
    pub role: String,
    /// The AI session that ran it for them, as its client said.
    pub ai_session: Option<String>,
    /// The command's path, `/<command>/<subcommand>`.
    pub command: String,
    /// The request, as JSON, its `--confirm` left out.
    pub request: String,
    /// The answer, as JSON, its personal fields and secrets masked, its
    /// first 1024 bytes.
    pub answer: String,
    /// The plan it answered, or ran.
    pub plan: Option<String>,
    /// Whether its answer was revealed whole, its personal fields unmasked.
    pub revealed: bool,
}

/// What `operator audit` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Audit {
    /// The rows, newest first.
    pub rows: Vec<Row>,
}

/// What an irreversible command answers without `--confirm`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Planned {
    /// What it would do: the command's own answer, run as a plan.
    pub plan: Value,
    /// The plan's id, which `--confirm` takes.
    pub plan_id: String,
    /// When it stops being confirmable, in milliseconds since the epoch.
    pub plan_expires: i64,
    /// The flag that runs it: `--confirm <plan_id>`, beside the same
    /// arguments.
    pub confirm: String,
    /// Always false: a plan changes nothing.
    pub changed: bool,
}

/// What the `operator` command, and an irreversible command's plan, answer:
/// the tool's `Answer` holds it as a variant, ahead of any that would read
/// its JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Reply {
    /// A credential issued.
    Issued(Issued),
    /// Credentials revoked.
    Revoked(Revoked),
    /// The credentials.
    Credentials(Credentials),
    /// The audit.
    Audit(Audit),
    /// An irreversible command's plan.
    Planned(Planned),
}

impl Outcome for Reply {
    fn exit_code(&self) -> u8 {
        0
    }

    fn http_status(&self) -> u16 {
        200
    }
}

/// The headers a client of tool `name` sends a server whose tool has
/// operators, its credential read from the optokens profile named after the
/// tool: `headers_from(name, name)`.
pub fn headers(name: &str) -> Vec<(&'static str, String)> {
    headers_from(name, name)
}

/// The headers a client of tool `name` sends a server whose tool has
/// operators: the operator's credential, from `<NAME>_OPERATOR_TOKEN`, else
/// the field of that name in the optokens profile `profile` (`optokens get
/// <profile> --field <NAME>_OPERATOR_TOKEN`), the project's where it is not
/// named after the tool, and the AI session's id, from
/// `<NAME>_AI_SESSION`, and the AI model that drives it, from
/// `<NAME>_AI_MODEL`, which a server that lists the models it admits
/// checks. Each is left out when nothing gives it.
pub fn headers_from(name: &str, profile: &str) -> Vec<(&'static str, String)> {
    let var = env_name(name, "OPERATOR_TOKEN");
    let token = given(name, "OPERATOR_TOKEN").or_else(|| optokens(profile, &var));
    let session = ai_session(name);
    let model = ai_model(name);
    let mut headers = Vec::new();
    if let Some(token) = token {
        headers.push((TOKEN_HEADER, token));
    }
    if let Some(session) = session {
        headers.push((AI_SESSION_HEADER, session));
    }
    if let Some(model) = model {
        headers.push((AI_MODEL_HEADER, model));
    }
    headers
}

/// The id of the AI session that runs tool `name`'s command, as
/// `<NAME>_AI_SESSION` says; none when it is unset or empty.
fn ai_session(name: &str) -> Option<String> {
    given(name, "AI_SESSION")
}

/// The AI model that drives tool `name`'s client, as `<NAME>_AI_MODEL`
/// says; none when it is unset or empty.
fn ai_model(name: &str) -> Option<String> {
    given(name, "AI_MODEL")
}

/// What tool `name`'s variable of `what` says; none when it is unset or
/// empty.
fn given(name: &str, what: &str) -> Option<String> {
    std::env::var(env_name(name, what))
        .ok()
        .filter(|value| !value.is_empty())
}

/// The field `field` of the optokens profile `profile`, if optokens is
/// installed and has it.
fn optokens(profile: &str, field: &str) -> Option<String> {
    let output = std::process::Command::new("optokens")
        .args(["get", profile, "--field", field])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let token = String::from_utf8(output.stdout).ok()?;
    (output.status.success() && !token.is_empty()).then_some(token)
}
