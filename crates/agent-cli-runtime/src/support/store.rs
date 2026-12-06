//! Support in the tool's store: [`Support`] keeps the tickets, their
//! attachments and the inbox, and answers the `support` command; the
//! tool's [`Push`] queues each reply's push inside the reply's own
//! transaction. What it decides is in the pure crate.

use std::{path::Path, sync::Arc};

use base64::{Engine, engine::general_purpose::STANDARD};

use super::{
    Attached, Attachment, CLOSE_IRREVERSIBLE, Closed, FEEDBACK_IRREVERSIBLE, Fetched, Given, Inbox,
    Message, MessageKind, READ_IRREVERSIBLE, REPLY_IRREVERSIBLE, Read, Replied, Reply, Replying,
    Showing, Shown, Submitted, SupportRequest, Ticket, Tickets,
};
use crate::{
    Attaching, File, LIMITS, Limits, Refusal, Refused, State, Undo, Who, admits_files, inbox_of,
    operator::{
        Mode,
        sql::{Got, Param, Place, Sql, rows},
    },
    operator_only, text_of,
    token::now,
    user_of,
};

/// The key of `runtime_config` that holds the version of the support
/// tables' steps, each store's own.
pub(crate) const VERSION: &str = "support.version";

/// The support tables on either store, `$id` the type of an id that is
/// the next one when a row is inserted, `$blob` the type of a file's
/// bytes: tickets, their attachments, and the inbox's messages, a reply
/// naming its ticket.
macro_rules! tables {
    ($id:literal, $blob:literal) => {
        concat!(
            "CREATE TABLE support_ticket (
                id ",
            $id,
            ",
                user_id text NOT NULL,
                text text NOT NULL,
                state text NOT NULL,
                at bigint NOT NULL,
                closed bigint
            );
            CREATE INDEX support_ticket_user ON support_ticket (user_id);
            CREATE TABLE support_attachment (
                id ",
            $id,
            ",
                ticket bigint NOT NULL REFERENCES support_ticket (id),
                kind text NOT NULL,
                name text NOT NULL,
                content_type text NOT NULL,
                bytes ",
            $blob,
            " NOT NULL
            );
            CREATE INDEX support_attachment_ticket ON support_attachment (ticket);
            CREATE TABLE support_message (
                id ",
            $id,
            ",
                user_id text NOT NULL,
                kind text NOT NULL,
                ticket bigint REFERENCES support_ticket (id),
                text text NOT NULL,
                at bigint NOT NULL,
                read_at bigint
            );
            CREATE INDEX support_message_user ON support_message (user_id);
            CREATE INDEX support_message_ticket ON support_message (ticket);"
        )
    };
}

/// The runtime's own migration steps of the support tables on SQLite, run
/// after the tool's on every open. Only ever appended.
#[cfg(feature = "db")]
pub(crate) const SQLITE_STEPS: &[&str] = &[tables!("INTEGER PRIMARY KEY", "BLOB")];

/// The same on Postgres.
#[cfg(feature = "postgres")]
pub(crate) const POSTGRES_STEPS: &[&str] = &[tables!(
    "bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY",
    "bytea"
)];

/// The store's connection inside a reply's transaction, which a [`Push`]
/// writes its queue with, on the tool's store: write with it beside the
/// reply, and never commit or roll it back, which the reply does.
pub enum Tx<'a> {
    #[cfg(feature = "db")]
    Sqlite(&'a rusqlite::Connection),
    #[cfg(feature = "postgres")]
    Postgres(&'a mut postgres::Client),
}

/// A reply sent, as the tool's [`Push`] queues its push.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pushed {
    /// The user it reaches.
    pub user: String,
    /// Its message in their inbox.
    pub message: i64,
    /// The ticket it answers.
    pub ticket: i64,
    /// What support wrote.
    pub text: String,
}

/// What [`Support::delete_user`] deleted of one user's support.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserDeleted {
    /// Their tickets.
    pub tickets: u64,
    /// Those tickets' files.
    pub attachments: u64,
    /// Their inbox's messages: support's replies and the tool's own.
    pub messages: u64,
}

/// The deletes of one user's support, `$1` the user, in the order the
/// tables' references allow: the messages (theirs, and any naming a ticket
/// of theirs), the files of their tickets, then the tickets.
const DELETE_USER: [&str; 3] = [
    "DELETE FROM support_message WHERE user_id = $1 \
     OR ticket IN (SELECT id FROM support_ticket WHERE user_id = $1)",
    "DELETE FROM support_attachment \
     WHERE ticket IN (SELECT id FROM support_ticket WHERE user_id = $1)",
    "DELETE FROM support_ticket WHERE user_id = $1",
];

/// The tool's own push, which the runtime has none of: called once for
/// each reply sent, inside its transaction before it commits, so the push
/// is queued if and only if the reply is. A plan never calls it. Its
/// refusal rolls the reply back, and the reply answers it.
pub trait Push: Send + Sync {
    /// Queues the push of `reply` to its user's devices, writing with
    /// `tx`, the reply's transaction, on the tool's store; the tool sends
    /// what it queued once it is committed, as its own job.
    fn queue(&self, tx: Tx<'_>, reply: &Pushed) -> Result<(), Refusal>;
}

/// A tool's support, in its store: what its `support` command answers.
/// Clone it to each server thread: it holds where the store is, never a
/// connection.
#[derive(Clone)]
pub struct Support {
    name: String,
    place: Place,
    steps: &'static [&'static str],
    limits: Limits,
    push: Option<Arc<dyn Push>>,
}

impl Support {
    /// Tool `name`'s support in its SQLite store, found as
    /// [`crate::db::Store::open`] finds it from `db` and migrated by
    /// `steps`, then by the support tables' own steps; held to [`LIMITS`]
    /// and pushing nothing until it says.
    #[cfg(feature = "db")]
    pub fn new(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
    ) -> Result<Support, Refusal> {
        Ok(Support::at(name, Place::sqlite(name, db)?, steps))
    }

    /// Tool `name`'s support in its Postgres store, otherwise as
    /// [`Support::new`].
    #[cfg(feature = "postgres")]
    pub fn postgres(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
    ) -> Result<Support, Refusal> {
        Ok(Support::at(name, Place::postgres(name, db)?, steps))
    }

    fn at(name: &str, place: Place, steps: &'static [&'static str]) -> Support {
        Support {
            name: name.to_owned(),
            place,
            steps,
            limits: LIMITS,
            push: None,
        }
    }

    /// The same support, held to `limits`, the tool's: the same its binary
    /// reads files with, and its `Api` takes.
    pub fn limited_to(mut self, limits: Limits) -> Support {
        self.limits = limits;
        self
    }

    /// The same support, each reply queued as a push by `push`.
    pub fn pushing(mut self, push: impl Push + 'static) -> Support {
        self.push = Some(Arc::new(push));
        self
    }

    /// Answers a `support` command of `who` in `mode`: a plan of a reply
    /// sends nothing. Its refusal is the tool's `Answer`.
    pub fn answer<A: From<Reply> + From<Refused>>(
        &self,
        who: &Who,
        request: SupportRequest,
        mode: Mode,
    ) -> A {
        let answered = match request {
            SupportRequest::Feedback {
                text,
                screenshot,
                diagnostics,
            } => self
                .feedback(who, &text, &screenshot, diagnostics.as_ref())
                .map(Reply::Submitted),
            SupportRequest::Inbox { user } => self.inbox(who, user.as_deref()).map(Reply::Inbox),
            SupportRequest::Read { message, dry_run } => {
                self.read(who, message, dry_run).map(Reply::Read)
            }
            SupportRequest::Tickets { state, user, limit } => self
                .tickets(who, state.as_deref(), user.as_deref(), limit)
                .map(Reply::Tickets),
            SupportRequest::Show { ticket } => self.show(who, ticket).map(Reply::Showing),
            SupportRequest::Attachment { attachment } => {
                self.attachment(who, attachment).map(Reply::Fetched)
            }
            SupportRequest::Reply { ticket, text, .. } => {
                self.reply(who, ticket, &text, mode).map(Reply::Replied)
            }
            SupportRequest::Close { ticket, dry_run } => {
                self.close(who, ticket, dry_run).map(Reply::Closed)
            }
        };
        match answered {
            Ok(reply) => A::from(reply),
            Err(refusal) => A::from(Refused::from(refusal)),
        }
    }

    /// `support feedback`: `who`'s `text`, with its `screenshots` and
    /// `diagnostics`, opens a ticket, in one transaction.
    pub fn feedback(
        &self,
        who: &Who,
        text: &str,
        screenshots: &[File],
        diagnostics: Option<&File>,
    ) -> Result<Submitted, Refusal> {
        let user = user_of(who, "feedback")?;
        let text = text_of(self.limits, "feedback", text)?;
        let shots: Vec<Attaching<'_>> = screenshots.iter().map(attaching).collect();
        admits_files(self.limits, &shots, diagnostics.map(attaching))?;
        let ticket = self.transaction(|store| {
            let ticket = one(rows(
                store,
                "INSERT INTO support_ticket (user_id, text, state, at) VALUES ($1, $2, $3, $4) \
                 RETURNING id",
                &[
                    Param::Text(user),
                    Param::Text(&text),
                    Param::Text(State::Open.name()),
                    Param::Int(now()),
                ],
                |row| row.int(0),
            )?)?;
            let screenshots = screenshots.iter().map(|file| (Attached::Screenshot, file));
            for (kind, file) in
                screenshots.chain(diagnostics.map(|file| (Attached::Diagnostics, file)))
            {
                store.write(
                    "INSERT INTO support_attachment (ticket, kind, name, content_type, bytes) \
                     VALUES ($1, $2, $3, $4, $5)",
                    &[
                        Param::Int(ticket),
                        Param::Text(kind.name()),
                        Param::Text(&file.name),
                        Param::Text(&file.content_type),
                        Param::Bytes(&file.bytes),
                    ],
                )?;
            }
            Ok(ticket)
        })?;
        Ok(Submitted {
            submitted: ticket,
            attachments: shots.len() as u64 + u64::from(diagnostics.is_some()),
            changed: true,
            undo: Undo::Irreversible,
            irreversible: FEEDBACK_IRREVERSIBLE.to_owned(),
        })
    }

    /// `support inbox`: the inbox `who` may read, `user` the one it names,
    /// oldest first, and how many of its messages are unread.
    pub fn inbox(&self, who: &Who, user: Option<&str>) -> Result<Inbox, Refusal> {
        let user = inbox_of(who, user)?;
        let messages = rows(
            &mut *self.store()?,
            "SELECT id, kind, ticket, text, at, read_at IS NOT NULL FROM support_message \
             WHERE user_id = $1 ORDER BY id",
            &[Param::Text(&user)],
            |row| Message {
                id: row.int(0),
                kind: MessageKind::named(&row.text(1)),
                ticket: row.maybe_int(2),
                text: row.text(3),
                at: row.int(4),
                read: row.bool(5),
            },
        )?;
        let unread = messages.iter().filter(|message| !message.read).count();
        Ok(Inbox {
            messages,
            unread: u64::try_from(unread).unwrap_or(u64::MAX),
        })
    }

    /// `support read`: `who`'s `message` marked read, or with `dry_run`
    /// whether it would be; `no_message` when it is none of theirs.
    pub fn read(&self, who: &Who, message: i64, dry_run: bool) -> Result<Read, Refusal> {
        let user = user_of(who, "marking a message read")?;
        let mut store = self.store()?;
        let unread = rows(
            &mut *store,
            "SELECT read_at IS NULL FROM support_message WHERE id = $1 AND user_id = $2",
            &[Param::Int(message), Param::Text(user)],
            |row| row.bool(0),
        )?
        .first()
        .copied()
        .ok_or(Refusal::NoMessage { message })?;
        let changed = if dry_run || !unread {
            unread
        } else {
            // Of two marks at once, one marks it.
            store.write(
                "UPDATE support_message SET read_at = $3 \
                 WHERE id = $1 AND user_id = $2 AND read_at IS NULL",
                &[Param::Int(message), Param::Text(user), Param::Int(now())],
            )? > 0
        };
        Ok(Read {
            read: message,
            changed,
            undo: if changed {
                Undo::Irreversible
            } else {
                Undo::Unchanged
            },
            irreversible: changed.then(|| READ_IRREVERSIBLE.to_owned()),
        })
    }

    /// `support tickets`: newest first, at most `limit`, those in `state`
    /// and of `user` when they name one.
    pub fn tickets(
        &self,
        who: &Who,
        state: Option<&str>,
        user: Option<&str>,
        limit: u32,
    ) -> Result<Tickets, Refusal> {
        operator_only(who)?;
        let state = match state {
            None => "",
            Some(name) => State::named(name)
                .ok_or_else(|| Refusal::BadRequest {
                    message: format!("{name} is no ticket's state"),
                })?
                .name(),
        };
        let tickets = rows(
            &mut *self.store()?,
            "SELECT t.id, t.user_id, t.state, t.text, t.at, \
             (SELECT count(*) FROM support_attachment a WHERE a.ticket = t.id), \
             (SELECT count(*) FROM support_message m WHERE m.ticket = t.id) \
             FROM support_ticket t WHERE ($1 = '' OR t.state = $1) AND ($2 = '' OR t.user_id = $2) \
             ORDER BY t.id DESC LIMIT $3",
            &[
                Param::Text(state),
                Param::Text(user.unwrap_or_default()),
                Param::Int(i64::from(limit)),
            ],
            |row| Ticket {
                id: row.int(0),
                user: row.text(1),
                state: row.text(2),
                text: Given(row.text(3)),
                at: row.int(4),
                attachments: count(row, 5),
                replies: count(row, 6),
            },
        )?;
        Ok(Tickets { tickets })
    }

    /// `support show`: `ticket` in full.
    pub fn show(&self, who: &Who, ticket: i64) -> Result<Showing, Refusal> {
        operator_only(who)?;
        let mut store = self.store()?;
        let shown = rows(
            &mut *store,
            "SELECT user_id, state, text, at, closed FROM support_ticket WHERE id = $1",
            &[Param::Int(ticket)],
            |row| Shown {
                id: ticket,
                user: row.text(0),
                state: row.text(1),
                text: Given(row.text(2)),
                at: row.int(3),
                closed: row.maybe_int(4),
                attachments: Vec::new(),
                replies: Vec::new(),
            },
        )?;
        let mut shown = shown
            .into_iter()
            .next()
            .ok_or(Refusal::NoTicket { ticket })?;
        shown.attachments = rows(
            &mut *store,
            "SELECT id, kind, name, content_type, CAST(length(bytes) AS bigint) \
             FROM support_attachment WHERE ticket = $1 ORDER BY id",
            &[Param::Int(ticket)],
            attachment,
        )?;
        shown.replies = rows(
            &mut *store,
            "SELECT id, text, at, read_at IS NOT NULL FROM support_message \
             WHERE ticket = $1 AND kind = $2 ORDER BY id",
            &[Param::Int(ticket), Param::Text(MessageKind::Reply.name())],
            |row| Replying {
                message: row.int(0),
                text: row.text(1),
                at: row.int(2),
                read: row.bool(3),
            },
        )?;
        Ok(Showing { ticket: shown })
    }

    /// `support attachment`: one file of a ticket, its bytes.
    pub fn attachment(&self, who: &Who, id: i64) -> Result<Fetched, Refusal> {
        operator_only(who)?;
        let found = rows(
            &mut *self.store()?,
            "SELECT id, kind, name, content_type, CAST(length(bytes) AS bigint), ticket, bytes \
             FROM support_attachment WHERE id = $1",
            &[Param::Int(id)],
            |row| Fetched {
                ticket: row.int(5),
                attachment: attachment(row),
                base64: Given(STANDARD.encode(row.bytes(6))),
            },
        )?;
        found
            .into_iter()
            .next()
            .ok_or(Refusal::NoAttachment { attachment: id })
    }

    /// `support reply`: `text` sent to `ticket`'s user, a message of their
    /// inbox, the ticket answered unless it was closed, and its push queued
    /// by the tool's [`Push`], all in one transaction. As a plan, what it
    /// would send, and nothing written.
    pub fn reply(
        &self,
        who: &Who,
        ticket: i64,
        text: &str,
        mode: Mode,
    ) -> Result<Replied, Refusal> {
        operator_only(who)?;
        let text = text_of(self.limits, "reply", text)?;
        let user = if mode == Mode::Plan {
            self.ticket(&mut *self.store()?, ticket)?.0
        } else {
            self.transaction(|store| {
                let user = loop {
                    // A close between the read and the write is seen, and
                    // read again: the state moves from the one it read.
                    let (user, state) = self.ticket(store, ticket)?;
                    let moved = store.write(
                        "UPDATE support_ticket SET state = $2 WHERE id = $1 AND state = $3",
                        &[
                            Param::Int(ticket),
                            Param::Text(state.replied().name()),
                            Param::Text(state.name()),
                        ],
                    )?;
                    if moved > 0 {
                        break user;
                    }
                };
                let message = one(rows(
                    store,
                    "INSERT INTO support_message (user_id, kind, ticket, text, at) \
                     VALUES ($1, $2, $3, $4, $5) RETURNING id",
                    &[
                        Param::Text(&user),
                        Param::Text(MessageKind::Reply.name()),
                        Param::Int(ticket),
                        Param::Text(&text),
                        Param::Int(now()),
                    ],
                    |row| row.int(0),
                )?)?;
                if let Some(push) = &self.push {
                    let pushed = Pushed {
                        user: user.clone(),
                        message,
                        ticket,
                        text: text.clone(),
                    };
                    push.queue(store.tx(), &pushed)?;
                }
                Ok(user)
            })?
        };
        Ok(Replied {
            replied: ticket,
            user,
            text,
            changed: true,
            undo: Undo::Irreversible,
            irreversible: REPLY_IRREVERSIBLE.to_owned(),
        })
    }

    /// `support close`: `ticket` closed, unless it was, or with `dry_run`
    /// whether it would be.
    pub fn close(&self, who: &Who, ticket: i64, dry_run: bool) -> Result<Closed, Refusal> {
        operator_only(who)?;
        let mut store = self.store()?;
        let (_, state) = self.ticket(&mut *store, ticket)?;
        let open = state != State::Closed;
        let changed = if dry_run || !open {
            open
        } else {
            // Of two closes at once, one closes it.
            store.write(
                "UPDATE support_ticket SET state = $2, closed = $3 WHERE id = $1 AND state <> $2",
                &[
                    Param::Int(ticket),
                    Param::Text(State::Closed.name()),
                    Param::Int(now()),
                ],
            )? > 0
        };
        Ok(Closed {
            closed: ticket,
            changed,
            undo: if changed {
                Undo::Irreversible
            } else {
                Undo::Unchanged
            },
            irreversible: changed.then(|| CLOSE_IRREVERSIBLE.to_owned()),
        })
    }

    /// Sends `user` a system message of the tool's own, such as a renewal's
    /// reminder, into the inbox beside support's replies: its id. It pushes
    /// nothing; the tool pushes it itself, if it does.
    pub fn notify(&self, user: &str, text: &str) -> Result<i64, Refusal> {
        let text = text_of(self.limits, "message", text)?;
        one(rows(
            &mut *self.store()?,
            "INSERT INTO support_message (user_id, kind, text, at) VALUES ($1, $2, $3, $4) \
             RETURNING id",
            &[
                Param::Text(user),
                Param::Text(MessageKind::System.name()),
                Param::Text(&text),
                Param::Int(now()),
            ],
            |row| row.int(0),
        )?)
    }

    /// Deletes every row of `user`'s support, their tickets, those tickets'
    /// files and their inbox, in one transaction of its own: what a tool
    /// deleting the user's account calls, when it deletes nothing else of
    /// theirs in the same store. A user with none deletes nothing.
    pub fn delete_user(&self, user: &str) -> Result<UserDeleted, Refusal> {
        self.transaction(|store| Support::delete_user_in(store.tx(), user))
    }

    /// The same as [`Support::delete_user`], written with `tx`, a
    /// transaction of the tool's own on its store, beside the rest of the
    /// account it deletes: the tool commits or rolls it back, and the
    /// support rows go with it. On SQLite a `rusqlite::Transaction` lends
    /// its connection; on Postgres a `postgres::Transaction` lends no
    /// client, so the tool begins it on the client itself (`BEGIN`, then
    /// `COMMIT`). A connection outside a transaction deletes each table on
    /// its own.
    pub fn delete_user_in(mut tx: Tx<'_>, user: &str) -> Result<UserDeleted, Refusal> {
        let [messages, attachments, tickets] = DELETE_USER;
        Ok(UserDeleted {
            messages: delete(&mut tx, messages, user)?,
            attachments: delete(&mut tx, attachments, user)?,
            tickets: delete(&mut tx, tickets, user)?,
        })
    }

    /// The user of `ticket`, and its state; `no_ticket` when there is none.
    fn ticket(&self, store: &mut dyn Sql, ticket: i64) -> Result<(String, State), Refusal> {
        let found = rows(
            store,
            "SELECT user_id, state FROM support_ticket WHERE id = $1",
            &[Param::Int(ticket)],
            |row| (row.text(0), row.text(1)),
        )?;
        let (user, state) = found
            .into_iter()
            .next()
            .ok_or(Refusal::NoTicket { ticket })?;
        let state = State::named(&state).ok_or_else(|| Refusal::Store {
            message: format!("ticket {ticket}'s state, {state}, is none support knows"),
        })?;
        Ok((user, state))
    }

    /// Runs `write` in one transaction of the store, which takes its write
    /// lock first: committed when it answers, rolled back when it refuses.
    fn transaction<T>(
        &self,
        write: impl FnOnce(&mut dyn Sql) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let mut store = self.store()?;
        store.begin()?;
        match write(&mut *store) {
            Ok(written) => {
                store.end(true)?;
                Ok(written)
            }
            Err(refusal) => {
                // The refusal is the answer; a connection that cannot roll
                // back is closed, which rolls it back.
                let _ = store.end(false);
                Err(refusal)
            }
        }
    }

    /// Its store, open: one connection, held for one read or write.
    fn store(&self) -> Result<Box<dyn Sql>, Refusal> {
        self.place.open(&self.name, self.steps)
    }
}

/// Runs `sql`, one of [`DELETE_USER`], for `user` with `tx`: how many rows
/// it deleted.
fn delete(tx: &mut Tx<'_>, sql: &str, user: &str) -> Result<u64, Refusal> {
    match tx {
        #[cfg(feature = "db")]
        Tx::Sqlite(connection) => connection
            .execute(&sql.replace('$', "?"), [user])
            .map(|deleted| u64::try_from(deleted).unwrap_or(0))
            .map_err(crate::store_failed),
        #[cfg(feature = "postgres")]
        Tx::Postgres(client) => client.execute(sql, &[&user]).map_err(crate::store_failed),
    }
}

/// What the pure crate reads of `file`.
fn attaching(file: &File) -> Attaching<'_> {
    Attaching {
        name: &file.name,
        content_type: &file.content_type,
        bytes: u64::try_from(file.bytes.len()).unwrap_or(u64::MAX),
    }
}

/// The one value `rows` read, as an `INSERT … RETURNING` answers it.
fn one(rows: Vec<i64>) -> Result<i64, Refusal> {
    rows.first().copied().ok_or_else(|| Refusal::Store {
        message: "an insert returned no id".to_owned(),
    })
}

/// A count, as the store answers one.
fn count(row: &dyn Got, column: usize) -> u64 {
    u64::try_from(row.int(column)).unwrap_or(0)
}

/// An attachment, from its row: id, kind, name, content type and size.
fn attachment(row: &dyn Got) -> Attachment {
    Attachment {
        id: row.int(0),
        kind: Attached::named(&row.text(1)),
        name: Given(row.text(2)),
        content_type: row.text(3),
        bytes: count(row, 4),
    }
}
