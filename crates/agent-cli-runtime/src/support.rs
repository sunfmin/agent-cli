//! A tool's support (`agent-cli help support`): a user's feedback opens a
//! ticket, with its screenshots and diagnostics; the operators list, read,
//! reply to and close tickets; a reply is a message of the user's inbox,
//! beside the tool's own system messages, pushed by the tool's own seam.
//!
//! The `support` command, its request and its answers need no store: the
//! feature `support-command` builds them alone, for a client build.
//! [`Support`] and [`Push`] are the feature `support`'s.

use std::borrow::Cow;

use clap::{Subcommand, builder::PossibleValuesParser};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::{
    DryRun, File, Outcome, PERSONAL, Refusal, Undo,
    file::FileArg,
    operator::{Confirm, Needs, Operated, ROLES},
};
pub use crate::{LIMITS, Limits, State, Who};

#[cfg(feature = "support")]
mod store;
#[cfg(all(feature = "support", feature = "postgres"))]
pub(crate) use store::POSTGRES_STEPS;
#[cfg(all(feature = "support", feature = "db"))]
pub(crate) use store::SQLITE_STEPS;
#[cfg(feature = "support")]
pub(crate) use store::VERSION;
#[cfg(feature = "support")]
pub use store::{Push, Pushed, Support, Tx, UserDeleted};

/// Why feedback cannot be undone, as its answer's `irreversible` says.
pub const FEEDBACK_IRREVERSIBLE: &str =
    "a ticket is closed, never withdrawn: support closes it with `support close`";

/// Why a message read cannot be undone, as its answer's `irreversible`
/// says.
pub const READ_IRREVERSIBLE: &str = "a message read stays read";

/// Why a reply cannot be undone, as its answer's `irreversible` says.
pub const REPLY_IRREVERSIBLE: &str = "the reply is in the user's inbox and pushed to their devices: a message sent is not taken back";

/// Why closing a ticket cannot be undone, as its answer's `irreversible`
/// says.
pub const CLOSE_IRREVERSIBLE: &str = "a closed ticket is not opened again: the user's next feedback opens another, and a reply still reaches them";

/// The most tickets `support tickets` answers unless `--limit` says.
pub const TICKETS_LISTED: u32 = 100;

/// The `support` command of a tool with support: the tool mounts it as
/// `#[command(subcommand)] Support(SupportCommand)` in its clap tree, reads
/// it into its `Request`'s `Support(SupportRequest)` with
/// [`SupportCommand::request`], and answers that with
/// [`Support::answer`]. A user sends feedback, reads their inbox and marks
/// a message read; an operator lists, shows, replies to and closes tickets.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum SupportCommand {
    /// Sends support the user's feedback, opening a ticket: a write, a user's, sent with their session.
    ///
    /// It answers `{"submitted": <ticket>, "attachments": <n>, "changed": true, "undo": null, "irreversible"}`. Support answers it with `support reply`, which reaches the user's inbox (`support inbox`). The text is at most 4000 characters; at most 5 screenshots, each an image, and one diagnostics file, any file, each at most 8 MiB, unless the tool holds them to less. An operator is refused `forbidden`.
    #[command(verbatim_doc_comment)]
    Feedback {
        /// What the user wrote.
        #[arg(long, verbatim_doc_comment)]
        text: String,
        /// A screenshot, an image; given once for each.
        #[arg(long, verbatim_doc_comment)]
        screenshot: Vec<FileArg>,
        /// The app's diagnostics, any file.
        #[arg(long, verbatim_doc_comment)]
        diagnostics: Option<FileArg>,
    },
    /// Lists an inbox, oldest first: support's replies and the tool's own system messages.
    ///
    /// It answers `{"messages": [{"id", "kind", "ticket", "text", "at", "read"}], "unread": <n>}`: `kind` `reply`, a reply to the ticket `ticket`, or `system`, the tool's own, `ticket` null; `at` in milliseconds since the epoch; `read` whether `support read` marked it; `unread` how many are not. A user lists their own; an operator names the user.
    #[command(verbatim_doc_comment)]
    Inbox {
        /// The user whose inbox it is: an operator's to give; a user may name only themselves.
        #[arg(long, verbatim_doc_comment)]
        user: Option<String>,
    },
    /// Marks a message of the user's inbox read, as the app does once its user opened it: a write, the user's.
    ///
    /// It answers `{"read": <id>, "changed": <bool>, "undo": null, "irreversible"}`, `changed` false and no `undo` when it was read before; a message of no such id in the caller's inbox is refused `no_message`.
    #[command(verbatim_doc_comment)]
    Read {
        /// The message's id, as `support inbox` answers it.
        #[arg(long, verbatim_doc_comment)]
        message: i64,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Lists the tickets, newest first: an operator's.
    ///
    /// It answers `{"tickets": [{"id", "user", "state", "text", "attachments", "replies", "at"}]}`, `state` `open`, `answered` or `closed`, `text` masked unless `--reveal`. It needs the role `reader`.
    #[command(verbatim_doc_comment)]
    Tickets {
        /// Only the tickets in this state.
        #[arg(long, value_parser = states(), verbatim_doc_comment)]
        state: Option<String>,
        /// Only the tickets of this user.
        #[arg(long, verbatim_doc_comment)]
        user: Option<String>,
        /// The most tickets it answers.
        #[arg(long, default_value_t = TICKETS_LISTED, verbatim_doc_comment)]
        limit: u32,
    },
    /// Shows a ticket in full, its attachments and support's replies: an operator's.
    ///
    /// It answers `{"ticket": {"id", "user", "state", "text", "at", "closed", "attachments": [{"id", "kind", "name", "content_type", "bytes"}], "replies": [{"message", "text", "at", "read"}]}}`, `text` and each attachment's `name` masked unless `--reveal`. It needs the role `reader`.
    #[command(verbatim_doc_comment)]
    Show {
        /// The ticket's id.
        #[arg(long, verbatim_doc_comment)]
        ticket: i64,
    },
    /// Answers one attachment of a ticket, its bytes in base64: an operator's.
    ///
    /// It answers `{"ticket", "attachment": {"id", "kind", "name", "content_type", "bytes"}, "base64"}`, `name` and `base64` masked unless `--reveal`. It needs the role `reader`, and `--reveal` the tool's highest.
    #[command(verbatim_doc_comment)]
    Attachment {
        /// The attachment's id, as `support show` lists it.
        #[arg(long, verbatim_doc_comment)]
        attachment: i64,
    },
    /// Replies to a ticket: the reply is a message of the user's inbox, pushed to their devices; irreversible, so planned first.
    ///
    /// Without `--confirm` it answers its plan, `{"plan": {"replied": <ticket>, "user", "text", "changed": true, "undo": null, "irreversible"}, "plan_id", "plan_expires", "confirm": "--confirm <plan_id>", "changed": false}`, and sends nothing: show the person the plan. With `--confirm <plan_id>` beside the same ticket and text, within 5 minutes, once, it sends the reply and answers the plan's answer. A ticket replied to is `answered`, one closed stays closed. It needs the role `support`.
    #[command(verbatim_doc_comment)]
    Reply {
        /// The ticket's id.
        #[arg(long, verbatim_doc_comment)]
        ticket: i64,
        /// The reply, as the user reads it.
        #[arg(long, verbatim_doc_comment)]
        text: String,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Closes a ticket: a write, an operator's.
    ///
    /// It answers `{"closed": <ticket>, "changed": <bool>, "undo": null, "irreversible"}`, `changed` false and no `undo` when it was closed before. It needs the role `support`.
    #[command(verbatim_doc_comment)]
    Close {
        /// The ticket's id.
        #[arg(long, verbatim_doc_comment)]
        ticket: i64,
        #[command(flatten)]
        dry_run: DryRun,
    },
}

/// The names of a ticket's states, as `--state` takes them.
fn states() -> PossibleValuesParser {
    PossibleValuesParser::new(State::ALL.map(State::name))
}

impl SupportCommand {
    /// The command as its `Request`'s `Support(…)`, its files read, each
    /// at most `limits.file` bytes: `too_large` or `bad_file` otherwise.
    pub fn request(self, limits: Limits) -> Result<SupportRequest, Refusal> {
        Ok(match self {
            SupportCommand::Feedback {
                text,
                screenshot,
                diagnostics,
            } => SupportRequest::Feedback {
                text,
                screenshot: screenshot
                    .iter()
                    .map(|file| file.read(limits.file))
                    .collect::<Result<_, _>>()?,
                diagnostics: diagnostics.map(|file| file.read(limits.file)).transpose()?,
            },
            SupportCommand::Inbox { user } => SupportRequest::Inbox { user },
            SupportCommand::Read {
                message,
                dry_run: DryRun { dry_run },
            } => SupportRequest::Read { message, dry_run },
            SupportCommand::Tickets { state, user, limit } => {
                SupportRequest::Tickets { state, user, limit }
            }
            SupportCommand::Show { ticket } => SupportRequest::Show { ticket },
            SupportCommand::Attachment { attachment } => SupportRequest::Attachment { attachment },
            SupportCommand::Reply {
                ticket,
                text,
                confirm,
            } => SupportRequest::Reply {
                ticket,
                text,
                confirm,
            },
            SupportCommand::Close {
                ticket,
                dry_run: DryRun { dry_run },
            } => SupportRequest::Close { ticket, dry_run },
        })
    }
}

/// A `support` command as data, the tool's `Request`'s `Support(…)`: over
/// HTTP its body, tagged `verb` beside the tool's own tag. Feedback's files
/// are each the name of the multipart part that holds it (`agent-cli help
/// serve`, "Files").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum SupportRequest {
    /// `support feedback`.
    Feedback {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        screenshot: Vec<File>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        diagnostics: Option<File>,
    },
    /// `support inbox`.
    Inbox {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user: Option<String>,
    },
    /// `support read`.
    Read {
        message: i64,
        #[serde(default)]
        dry_run: bool,
    },
    /// `support tickets`.
    Tickets {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(schema_with = "maybe_state")]
        state: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user: Option<String>,
        #[serde(default = "tickets_listed")]
        limit: u32,
    },
    /// `support show`.
    Show { ticket: i64 },
    /// `support attachment`.
    Attachment { attachment: i64 },
    /// `support reply`.
    Reply {
        ticket: i64,
        text: String,
        #[serde(flatten)]
        confirm: Confirm,
    },
    /// `support close`.
    Close {
        ticket: i64,
        #[serde(default)]
        dry_run: bool,
    },
}

/// `--limit`'s default, when a body leaves it out.
fn tickets_listed() -> u32 {
    TICKETS_LISTED
}

/// What each `support` command needs of its caller, which the tool's
/// match delegates to: a user is dispatched with the least role, so the
/// role admits them, and [`Support`] refuses what is not theirs. Feedback
/// is no write the audit takes: its request holds what the user gave,
/// personal, and their files, which an audit row would keep whole.
impl Operated for SupportRequest {
    fn needs(&self) -> Needs {
        let [reader, support, _] = ROLES;
        match self {
            SupportRequest::Feedback { .. }
            | SupportRequest::Inbox { .. }
            | SupportRequest::Tickets { .. }
            | SupportRequest::Show { .. }
            | SupportRequest::Attachment { .. } => Needs::read(reader),
            SupportRequest::Read { .. } => Needs::write(reader),
            SupportRequest::Close { .. } => Needs::write(support),
            SupportRequest::Reply { .. } => Needs::irreversible(support),
        }
    }

    fn confirm(&mut self) -> Option<String> {
        match self {
            SupportRequest::Reply { confirm, .. } => confirm.take(),
            _ => None,
        }
    }
}

/// What a user gave, as text (what they wrote, a file's name or bytes):
/// personal, so masked whole, `[redacted]`, to an operator unless revealed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Given(pub String);

impl JsonSchema for Given {
    fn schema_name() -> Cow<'static, str> {
        "Given".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "What a user gave: masked whole, `[redacted]`, to an operator unless revealed.",
            (PERSONAL): "text",
        })
    }
}

/// A ticket's state's schema: one of the names of [`State`].
fn state_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "enum": State::ALL.map(State::name) })
}

/// The schema of `--state`, none or one of the names of [`State`].
fn maybe_state(_: &mut SchemaGenerator) -> Schema {
    let [open, answered, closed] = State::ALL.map(State::name);
    json_schema!({ "type": ["string", "null"], "enum": [open, answered, closed, null] })
}

/// What a message of an inbox is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// Support's reply to a ticket.
    Reply,
    /// The tool's own, such as a renewal's reminder: [`Support::notify`].
    System,
}

impl MessageKind {
    /// The kind's name, as the store holds it.
    pub fn name(self) -> &'static str {
        match self {
            MessageKind::Reply => "reply",
            MessageKind::System => "system",
        }
    }

    /// The kind `name` names; a system message otherwise.
    pub fn named(name: &str) -> MessageKind {
        match name {
            "reply" => MessageKind::Reply,
            _ => MessageKind::System,
        }
    }
}

/// What a file attached to feedback is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Attached {
    Screenshot,
    Diagnostics,
}

impl Attached {
    /// The kind's name, as the store holds it.
    pub fn name(self) -> &'static str {
        match self {
            Attached::Screenshot => "screenshot",
            Attached::Diagnostics => "diagnostics",
        }
    }

    /// The kind `name` names; diagnostics otherwise.
    pub fn named(name: &str) -> Attached {
        match name {
            "screenshot" => Attached::Screenshot,
            _ => Attached::Diagnostics,
        }
    }
}

/// What `support feedback` answers: the ticket it opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Submitted {
    /// The ticket's id.
    pub submitted: i64,
    /// How many files it took.
    pub attachments: u64,
    /// Always true: a ticket was opened.
    pub changed: bool,
    /// `null`: a ticket is closed, never withdrawn.
    pub undo: Undo,
    /// Why it cannot be undone.
    pub irreversible: String,
}

/// One message of an inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Message {
    /// Its id, which `support read` takes.
    pub id: i64,
    /// A reply of support's, or the tool's own.
    pub kind: MessageKind,
    /// The ticket a reply answers; none for a system message.
    pub ticket: Option<i64>,
    /// What it says: support's words, or the tool's.
    pub text: String,
    /// When it was sent, in milliseconds since the epoch.
    pub at: i64,
    /// Whether its user marked it read.
    pub read: bool,
}

/// What `support inbox` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Inbox {
    /// The messages, oldest first.
    pub messages: Vec<Message>,
    /// How many of them are not read.
    pub unread: u64,
}

/// What `support read` answers: the message, and whether it was unread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The message.
    pub read: i64,
    /// Whether it was unread, and is read now.
    pub changed: bool,
    /// `null` when it changed something.
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
    /// Why it cannot be undone, when it changed something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irreversible: Option<String>,
}

/// A ticket, as `support tickets` lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    /// Its id.
    pub id: i64,
    /// The user who sent it.
    pub user: String,
    /// `open`, `answered` or `closed`.
    #[schemars(schema_with = "state_schema")]
    pub state: String,
    /// What the user wrote.
    pub text: Given,
    /// How many files it holds.
    pub attachments: u64,
    /// How many replies support sent.
    pub replies: u64,
    /// When it was sent, in milliseconds since the epoch.
    pub at: i64,
}

/// What `support tickets` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tickets {
    /// The tickets, newest first.
    pub tickets: Vec<Ticket>,
}

/// A file attached to a ticket, never its bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    /// Its id, which `support attachment` takes.
    pub id: i64,
    /// A screenshot, or the diagnostics.
    pub kind: Attached,
    /// The file's name, as the app sent it.
    pub name: Given,
    /// Its content type.
    pub content_type: String,
    /// Its size, in bytes.
    pub bytes: u64,
}

/// A reply to a ticket, as the ticket shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Replying {
    /// Its message in the user's inbox.
    pub message: i64,
    /// What support wrote.
    pub text: String,
    /// When it was sent, in milliseconds since the epoch.
    pub at: i64,
    /// Whether the user has read it.
    pub read: bool,
}

/// A ticket in full.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    /// Its id.
    pub id: i64,
    /// The user who sent it.
    pub user: String,
    /// `open`, `answered` or `closed`.
    #[schemars(schema_with = "state_schema")]
    pub state: String,
    /// What the user wrote.
    pub text: Given,
    /// When it was sent, in milliseconds since the epoch.
    pub at: i64,
    /// When it was closed, if it was.
    pub closed: Option<i64>,
    /// Its files.
    pub attachments: Vec<Attachment>,
    /// Support's replies, oldest first.
    pub replies: Vec<Replying>,
}

/// What `support show` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Showing {
    /// The ticket.
    pub ticket: Shown,
}

/// What `support attachment` answers: one file, its bytes in base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fetched {
    /// Its ticket.
    pub ticket: i64,
    /// The file.
    pub attachment: Attachment,
    /// Its bytes, in base64.
    pub base64: Given,
}

/// What `support reply` answers, and plans: a plan and its run answer it
/// alike, so a confirm runs what the operator read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Replied {
    /// The ticket.
    pub replied: i64,
    /// The user it reaches.
    pub user: String,
    /// What support wrote: its own words, never masked.
    pub text: String,
    /// Always true: a reply is sent.
    pub changed: bool,
    /// `null`: a message sent is not taken back.
    pub undo: Undo,
    /// Why it cannot be undone.
    pub irreversible: String,
}

/// What `support close` answers: the ticket, and whether it was open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Closed {
    /// The ticket.
    pub closed: i64,
    /// Whether it was not closed yet.
    pub changed: bool,
    /// `null` when it changed something.
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
    /// Why it cannot be undone, when it changed something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irreversible: Option<String>,
}

/// What a `support` command answers: the tool's `Answer` holds it as a
/// variant, ahead of any that would read its JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Reply {
    Submitted(Submitted),
    Inbox(Inbox),
    Read(Read),
    Tickets(Tickets),
    Showing(Showing),
    Fetched(Fetched),
    Replied(Replied),
    Closed(Closed),
}

impl Outcome for Reply {
    fn exit_code(&self) -> u8 {
        0
    }

    fn http_status(&self) -> u16 {
        200
    }
}
