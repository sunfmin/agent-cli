//! A store's changes (`agent-cli help database`, "Changes"): each write
//! that changed something appends, in its own transaction, one row of the
//! runtime's table `changes` per thing it changed, its JSON before and
//! after, personal fields masked; [`Changes`] answers them after a cursor,
//! once or as a stream, and a read answers the store's cursor beside its
//! data ([`Log::cursor`]) so its caller follows on from it without a gap.
//!
//! The command, a change and the page of them need no store: the feature
//! `changes-command` builds them alone, for a client build. [`Edit`],
//! [`Log`] and [`Changes`] are the store's, `db`'s or `postgres`'s.

use clap::Args;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Outcome;
#[cfg(any(feature = "db", feature = "postgres"))]
pub(crate) use store::VERSION;
#[cfg(any(feature = "db", feature = "postgres"))]
pub use store::{Changes, Edit, Log};
#[cfg(feature = "postgres")]
pub(crate) use store::{POSTGRES_STEPS, pg_cursor};
#[cfg(feature = "db")]
pub(crate) use store::{SQLITE_STEPS, sqlite_cursor};

/// `<name> changes`, and its `Request`: the tool mounts it as
/// `Changes(ChangesCommand)` and hands it to [`Changes::answer`], a stream
/// command whose events are the changes `--follow` follows.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChangesCommand {
    /// Answers the changes after this cursor, the one a read or `changes` answered; else every change the store keeps.
    #[arg(long, value_name = "CURSOR", verbatim_doc_comment)]
    pub since: Option<String>,
    /// Answers only the changes to things of this kind, such as `entry`.
    #[arg(long, verbatim_doc_comment)]
    pub kind: Option<String>,
    /// Answers at most this many changes, 100 unless given; with `--follow`, ends after this many, unless none is given.
    #[arg(long, value_name = "N", verbatim_doc_comment)]
    pub limit: Option<u32>,
    /// Prints each change as an event as its write commits, until its reader closes it: a stream.
    #[arg(long, verbatim_doc_comment)]
    #[serde(default)]
    pub follow: bool,
}

/// What one write did to one thing, as `changes` answers it: a row of the
/// table `changes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// Its cursor: `changes --since` it answers the changes after it.
    pub cursor: String,
    /// When its write appended it, in milliseconds since the epoch.
    pub at: i64,
    /// The tool's name for the kind of thing it changed, such as `entry`.
    pub kind: String,
    /// The thing's id, as text.
    pub id: String,
    /// The thing before, as JSON, its personal fields masked; `null` for
    /// one the write created.
    pub from: Option<Value>,
    /// The thing after, as JSON, its personal fields masked; `null` for
    /// one the write deleted.
    pub to: Option<Value>,
}

/// `changes`'s answer: the changes after the cursor it was given, oldest
/// first, and the cursor to give it next. `--follow` emits its changes as
/// events, and answers none of them again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Page {
    /// The changes, oldest first.
    pub changes: Vec<Change>,
    /// The cursor to pass as `--since` next: past every change answered.
    pub cursor: String,
}

impl Outcome for Page {
    fn exit_code(&self) -> u8 {
        0
    }

    fn http_status(&self) -> u16 {
        200
    }
}

#[cfg(any(feature = "db", feature = "postgres"))]
mod store {
    use std::{thread, time::Duration};

    use schemars::JsonSchema;
    use serde::Serialize;
    use serde_json::Value;

    use super::{Change, ChangesCommand, Page};
    use crate::{
        CHANGES_LIMIT, Refusal, Refused, admitted, cursor_after, cursor_of, cursor_seq,
        personal::redact, prune_before, retention_ms, store_failed as failed, stream::Events,
    };

    /// The key of `runtime_config` that holds the version of the table
    /// `changes`.
    pub(crate) const VERSION: &str = "changes.version";
    /// The key of `runtime_config` that holds the seq through which changes
    /// were pruned: a cursor before it is expired.
    const PRUNED: &str = "changes.pruned";
    /// The key of `runtime_config` that holds how many days changes are
    /// kept; with none, the pure crate's default.
    const RETENTION: &str = "changes.retention_days";

    /// Now, in milliseconds since the epoch.
    fn now() -> i64 {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        since.map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
    }

    /// How often `--follow` reads the store again, as `job follow` does.
    const POLL: Duration = Duration::from_millis(20);

    /// The table `changes` on SQLite: its seq never reused, though every
    /// row before it is pruned.
    #[cfg(feature = "db")]
    pub(crate) const SQLITE_STEPS: &[&str] = &["
        CREATE TABLE changes (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            at INTEGER NOT NULL,
            kind TEXT NOT NULL,
            id TEXT NOT NULL,
            from_json TEXT,
            to_json TEXT
        );
        CREATE INDEX changes_at ON changes (at);
        CREATE INDEX changes_kind ON changes (kind, seq);"];

    /// The same on Postgres.
    #[cfg(feature = "postgres")]
    pub(crate) const POSTGRES_STEPS: &[&str] = &["
        CREATE TABLE changes (
            seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            at bigint NOT NULL,
            kind text NOT NULL,
            id text NOT NULL,
            from_json text,
            to_json text
        );
        CREATE INDEX changes_at ON changes (at);
        CREATE INDEX changes_kind ON changes (kind, seq);"];

    /// What one write did to one thing, about to be appended: the thing's
    /// kind and id, and its JSON before and after, masked.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Edit {
        kind: String,
        id: String,
        from: Option<Value>,
        to: Option<Value>,
    }

    impl Edit {
        /// The change of the thing of kind `kind` and id `id` from `from`
        /// to `to`, none for one created or deleted: each as its JSON, each
        /// field the schema of `T` marks personal masked as an answer's is
        /// (`agent-cli help operators`), so the store never keeps it whole.
        pub fn of<T: Serialize + JsonSchema>(
            kind: &str,
            id: impl ToString,
            from: Option<&T>,
            to: Option<&T>,
        ) -> Result<Edit, Refusal> {
            Ok(Edit {
                kind: kind.to_owned(),
                id: id.to_string(),
                from: from.map(masked).transpose()?,
                to: to.map(masked).transpose()?,
            })
        }
    }

    /// `thing` as JSON, its personal fields masked.
    fn masked<T: Serialize + JsonSchema>(thing: &T) -> Result<Value, Refusal> {
        let mut value = serde_json::to_value(thing).map_err(failed)?;
        redact::<T>(&mut value);
        Ok(value)
    }

    /// A transaction of the store, its changes appended and its cursor
    /// read inside it: a write's, a read's. Implemented for each driver's
    /// connection and transaction.
    pub trait Log {
        /// Appends `edits`, in this transaction: each a row of `changes`,
        /// seen by a reader once, and only once, the transaction commits.
        /// On Postgres it first takes the table's lock, held to the end of
        /// the transaction, so changes commit in the order of their seqs.
        /// It prunes the changes past the store's retention.
        fn append(&mut self, edits: &[Edit]) -> Result<(), Refusal>;

        /// The store's cursor, read in this transaction: a read answers it
        /// beside its data, read in the same transaction, so `changes
        /// --since` it answers every change after what it read, once. On
        /// Postgres the read's transaction is `REPEATABLE READ`, so its
        /// statements see one snapshot.
        fn cursor(&mut self) -> Result<String, Refusal>;

        /// Keeps the changes `days` days from now on: the store's config.
        fn retain(&mut self, days: u64) -> Result<(), Refusal>;
    }

    /// A statement's parameter.
    #[derive(Clone, Copy)]
    enum Param<'a> {
        Int(i64),
        Text(&'a str),
        Maybe(Option<&'a str>),
    }

    /// One driver's connection, a statement at a time: what [`Log`] and
    /// [`Changes`] say once for both stores.
    trait Sql {
        /// Whether it is Postgres, whose appends take the table's lock.
        const POSTGRES: bool;
        fn run(&mut self, sql: &str, params: &[Param<'_>]) -> Result<(), Refusal>;
        /// The first column of the first row, as an integer: none for no
        /// row or `NULL`.
        fn int(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<i64>, Refusal>;
        /// The first column of the first row, as text.
        fn text(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<String>, Refusal>;
        /// Every row, each a change of the table's columns `seq, at, kind,
        /// id, from_json, to_json`.
        fn changes(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Change>, Refusal>;
    }

    fn config(sql: &mut impl Sql, key: &str) -> Result<Option<String>, Refusal> {
        sql.text(
            "SELECT value FROM runtime_config WHERE key = $1",
            &[Param::Text(key)],
        )
    }

    fn set_config(sql: &mut impl Sql, key: &str, value: &str) -> Result<(), Refusal> {
        sql.run(
            "INSERT INTO runtime_config (key, value) VALUES ($1, $2) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            &[Param::Text(key), Param::Text(value)],
        )
    }

    /// The seq through which changes were pruned, 0 when none were.
    fn pruned(sql: &mut impl Sql) -> Result<i64, Refusal> {
        Ok(config(sql, PRUNED)?
            .and_then(|seq| seq.parse().ok())
            .unwrap_or(0))
    }

    /// The store's last seq: its last change's, else the last it pruned.
    fn last(sql: &mut impl Sql) -> Result<i64, Refusal> {
        let seq = sql.int("SELECT max(seq) FROM changes", &[])?.unwrap_or(0);
        Ok(seq.max(pruned(sql)?))
    }

    fn append<S: Sql>(sql: &mut S, edits: &[Edit]) -> Result<(), Refusal> {
        if edits.is_empty() {
            return Ok(());
        }
        if S::POSTGRES {
            sql.run("LOCK TABLE changes IN EXCLUSIVE MODE", &[])?;
        }
        let at = now();
        prune(sql, at)?;
        for edit in edits {
            let from = edit.from.as_ref().map(Value::to_string);
            let to = edit.to.as_ref().map(Value::to_string);
            sql.run(
                "INSERT INTO changes (at, kind, id, from_json, to_json) VALUES ($1, $2, $3, $4, $5)",
                &[
                    Param::Int(at),
                    Param::Text(&edit.kind),
                    Param::Text(&edit.id),
                    Param::Maybe(from.as_deref()),
                    Param::Maybe(to.as_deref()),
                ],
            )?;
        }
        Ok(())
    }

    /// Deletes the changes appended before the retention, at `now`, and
    /// keeps the seq through which it did.
    fn prune(sql: &mut impl Sql, now: i64) -> Result<(), Refusal> {
        let retention = retention_ms(config(sql, RETENTION)?.as_deref())?;
        let before = prune_before(now, retention);
        let Some(through) = sql.int(
            "SELECT max(seq) FROM changes WHERE at < $1",
            &[Param::Int(before)],
        )?
        else {
            return Ok(());
        };
        sql.run(
            "DELETE FROM changes WHERE seq <= $1",
            &[Param::Int(through)],
        )?;
        if through > pruned(sql)? {
            set_config(sql, PRUNED, &cursor_of(through))?;
        }
        Ok(())
    }

    /// The page of changes after `since` (none: from the oldest kept), of
    /// `kind` when given, at most `limit`: refused `cursor_expired` when
    /// what came after `since` was pruned. One read, in one transaction
    /// its caller holds.
    fn page(
        sql: &mut impl Sql,
        since: Option<i64>,
        kind: Option<&str>,
        limit: u32,
    ) -> Result<Page, Refusal> {
        let pruned = pruned(sql)?;
        let since = match since {
            Some(since) => {
                admitted(since, pruned)?;
                since
            }
            None => pruned,
        };
        let changes = sql.changes(
            "SELECT seq, at, kind, id, from_json, to_json FROM changes \
             WHERE seq > $1 AND ($2 IS NULL OR kind = $2) ORDER BY seq LIMIT $3",
            &[
                Param::Int(since),
                Param::Maybe(kind),
                Param::Int(i64::from(limit)),
            ],
        )?;
        let full = changes.len() >= usize::try_from(limit).unwrap_or(usize::MAX);
        let read = changes
            .last()
            .and_then(|change| cursor_seq(&change.cursor).ok());
        let cursor = cursor_after(since, read, full, last(sql)?);
        Ok(Page {
            changes,
            cursor: cursor_of(cursor),
        })
    }

    /// Where a tool's changes are: its store.
    #[derive(Clone, Debug)]
    enum Place {
        /// The SQLite store at this path.
        #[cfg(feature = "db")]
        Sqlite(std::path::PathBuf),
        /// The Postgres store at this connection string.
        #[cfg(feature = "postgres")]
        Postgres(String),
    }

    /// A tool's changes, in its store: what `changes` answers.
    #[derive(Clone, Debug)]
    pub struct Changes {
        name: String,
        place: Place,
        steps: &'static [&'static str],
    }

    /// The store, open, read one transaction at a time.
    enum Open {
        #[cfg(feature = "db")]
        Sqlite(crate::db::Store),
        #[cfg(feature = "postgres")]
        Postgres(crate::pg::Store),
    }

    impl Changes {
        /// The changes of tool `name`, in its SQLite store, the one
        /// [`crate::db::Store::open`] opens from `db` and `steps`.
        #[cfg(feature = "db")]
        pub fn new(
            name: &str,
            db: Option<&std::path::Path>,
            steps: &'static [&'static str],
        ) -> Result<Changes, Refusal> {
            let place = Place::Sqlite(crate::db::Store::path(name, db)?);
            Ok(Changes {
                name: name.to_owned(),
                place,
                steps,
            })
        }

        /// The changes of tool `name`, in its Postgres store, the one
        /// [`crate::pg::Store::open`] opens from `db` and `steps`.
        #[cfg(feature = "postgres")]
        pub fn postgres(
            name: &str,
            db: Option<&std::path::Path>,
            steps: &'static [&'static str],
        ) -> Result<Changes, Refusal> {
            let place = Place::Postgres(crate::pg::Store::url(name, db)?);
            Ok(Changes {
                name: name.to_owned(),
                place,
                steps,
            })
        }

        /// Answers `command`: the changes after its `--since`, of its
        /// `--kind`, at most its `--limit`, and the cursor to pass next;
        /// with `--follow`, a stream: each change emitted on `events` as
        /// its write commits, read again every 20 ms, until the reader
        /// closes it (`closed`) or `--limit` changes were emitted, then
        /// the cursor past them.
        pub fn answer<A: From<Page> + From<Refused>>(
            &self,
            command: ChangesCommand,
            events: &mut Events<'_>,
        ) -> A {
            self.answered(command, events)
                .unwrap_or_else(|refusal| A::from(Refused::from(refusal)))
        }

        fn answered<A: From<Page>>(
            &self,
            command: ChangesCommand,
            events: &mut Events<'_>,
        ) -> Result<A, Refusal> {
            let mut since = command.since.as_deref().map(cursor_seq).transpose()?;
            let kind = command.kind.as_deref();
            let mut store = self.open()?;
            if !command.follow {
                let limit = command.limit.unwrap_or(CHANGES_LIMIT);
                return Ok(A::from(store.page(since, kind, limit)?));
            }
            let mut left = command.limit;
            loop {
                let limit = left.unwrap_or(CHANGES_LIMIT).min(CHANGES_LIMIT);
                let page = store.page(since, kind, limit)?;
                for change in &page.changes {
                    events.emit(change)?;
                }
                let emitted = u32::try_from(page.changes.len()).unwrap_or(u32::MAX);
                since = Some(cursor_seq(&page.cursor)?);
                left = left.map(|left| left.saturating_sub(emitted));
                if left == Some(0) {
                    return Ok(A::from(Page {
                        changes: Vec::new(),
                        cursor: page.cursor,
                    }));
                }
                if page.changes.is_empty() {
                    thread::sleep(POLL);
                }
            }
        }

        fn open(&self) -> Result<Open, Refusal> {
            Ok(match &self.place {
                #[cfg(feature = "db")]
                Place::Sqlite(path) => {
                    Open::Sqlite(crate::db::Store::open(&self.name, Some(path), self.steps)?)
                }
                #[cfg(feature = "postgres")]
                Place::Postgres(url) => Open::Postgres(crate::pg::Store::open(
                    &self.name,
                    Some(std::path::Path::new(url)),
                    self.steps,
                )?),
            })
        }
    }

    impl Open {
        /// One page, read in a transaction of its own: on Postgres
        /// `REPEATABLE READ`, so its cursor and its changes are of one
        /// snapshot.
        fn page(
            &mut self,
            since: Option<i64>,
            kind: Option<&str>,
            limit: u32,
        ) -> Result<Page, Refusal> {
            match self {
                #[cfg(feature = "db")]
                Open::Sqlite(store) => {
                    let transaction = store.connection().transaction().map_err(failed)?;
                    page(&mut Lite(&transaction), since, kind, limit)
                }
                #[cfg(feature = "postgres")]
                Open::Postgres(store) => {
                    let mut transaction = store
                        .client()
                        .build_transaction()
                        .isolation_level(postgres::IsolationLevel::RepeatableRead)
                        .read_only(true)
                        .start()
                        .map_err(failed)?;
                    page(&mut Pg(&mut transaction), since, kind, limit)
                }
            }
        }
    }

    /// A SQLite connection, in or out of a transaction.
    #[cfg(feature = "db")]
    struct Lite<'c>(&'c rusqlite::Connection);

    #[cfg(feature = "db")]
    impl Lite<'_> {
        /// `params` as rusqlite binds them, and `sql` with its `$n`
        /// written `?n`.
        fn bound(sql: &str, params: &[Param<'_>]) -> (String, Vec<rusqlite::types::Value>) {
            use rusqlite::types::Value as V;
            let values = params
                .iter()
                .map(|param| match param {
                    Param::Int(int) => V::Integer(*int),
                    Param::Text(text) => V::Text((*text).to_owned()),
                    Param::Maybe(maybe) => maybe.map_or(V::Null, |text| V::Text(text.to_owned())),
                })
                .collect();
            (sql.replace('$', "?"), values)
        }
    }

    #[cfg(feature = "db")]
    impl Sql for Lite<'_> {
        const POSTGRES: bool = false;

        fn run(&mut self, sql: &str, params: &[Param<'_>]) -> Result<(), Refusal> {
            let (sql, values) = Lite::bound(sql, params);
            self.0
                .execute(&sql, rusqlite::params_from_iter(values))
                .map(|_| ())
                .map_err(failed)
        }

        fn int(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<i64>, Refusal> {
            let (sql, values) = Lite::bound(sql, params);
            use rusqlite::OptionalExtension;
            let row = self
                .0
                .query_row(&sql, rusqlite::params_from_iter(values), |row| row.get(0))
                .optional()
                .map_err(failed)?;
            Ok(row.flatten())
        }

        fn text(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<String>, Refusal> {
            let (sql, values) = Lite::bound(sql, params);
            use rusqlite::OptionalExtension;
            let row = self
                .0
                .query_row(&sql, rusqlite::params_from_iter(values), |row| row.get(0))
                .optional()
                .map_err(failed)?;
            Ok(row.flatten())
        }

        fn changes(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Change>, Refusal> {
            let (sql, values) = Lite::bound(sql, params);
            let mut statement = self.0.prepare(&sql).map_err(failed)?;
            let rows = statement
                .query_map(rusqlite::params_from_iter(values), |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter().map(change).collect()
        }
    }

    /// A Postgres client or transaction.
    #[cfg(feature = "postgres")]
    struct Pg<'c, C>(&'c mut C);

    #[cfg(feature = "postgres")]
    fn pg_bound<'a>(params: &'a [Param<'a>]) -> Vec<&'a (dyn postgres::types::ToSql + Sync)> {
        params
            .iter()
            .map(|param| -> &(dyn postgres::types::ToSql + Sync) {
                match param {
                    Param::Int(int) => int,
                    Param::Text(text) => text,
                    Param::Maybe(maybe) => maybe,
                }
            })
            .collect()
    }

    #[cfg(feature = "postgres")]
    impl<C: postgres::GenericClient> Sql for Pg<'_, C> {
        const POSTGRES: bool = true;

        fn run(&mut self, sql: &str, params: &[Param<'_>]) -> Result<(), Refusal> {
            self.0
                .execute(sql, &pg_bound(params))
                .map(|_| ())
                .map_err(failed)
        }

        fn int(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<i64>, Refusal> {
            let row = self.0.query_opt(sql, &pg_bound(params)).map_err(failed)?;
            row.map(|row| row.try_get(0))
                .transpose()
                .map(Option::flatten)
                .map_err(failed)
        }

        fn text(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Option<String>, Refusal> {
            let row = self.0.query_opt(sql, &pg_bound(params)).map_err(failed)?;
            row.map(|row| row.try_get(0))
                .transpose()
                .map(Option::flatten)
                .map_err(failed)
        }

        fn changes(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Change>, Refusal> {
            // A parameter Postgres would otherwise infer from `$2 IS NULL`
            // alone, untyped.
            let sql = sql.replace("$2 IS NULL", "$2::text IS NULL");
            let rows = self.0.query(&sql, &pg_bound(params)).map_err(failed)?;
            rows.iter()
                .map(|row| {
                    let read = (|| {
                        Ok::<_, postgres::Error>((
                            row.try_get(0)?,
                            row.try_get(1)?,
                            row.try_get(2)?,
                            row.try_get(3)?,
                            row.try_get(4)?,
                            row.try_get(5)?,
                        ))
                    })();
                    change(read.map_err(failed)?)
                })
                .collect()
        }
    }

    /// A row of `changes`, its columns in order, as a change.
    #[allow(clippy::type_complexity)]
    fn change(
        (seq, at, kind, id, from, to): (i64, i64, String, String, Option<String>, Option<String>),
    ) -> Result<Change, Refusal> {
        let json = |text: Option<String>| {
            text.map(|text| serde_json::from_str(&text))
                .transpose()
                .map_err(failed)
        };
        Ok(Change {
            cursor: cursor_of(seq),
            at,
            kind,
            id,
            from: json(from)?,
            to: json(to)?,
        })
    }

    /// Each driver's connection and transaction keeps its changes the
    /// one way, through [`Sql`].
    macro_rules! log {
        ($($type:ty => |$this:ident| $wrap:expr),* $(,)?) => {
            $(
                impl Log for $type {
                    fn append(&mut self, edits: &[Edit]) -> Result<(), Refusal> {
                        let $this = self;
                        append(&mut $wrap, edits)
                    }

                    fn cursor(&mut self) -> Result<String, Refusal> {
                        let $this = self;
                        last(&mut $wrap).map(cursor_of)
                    }

                    fn retain(&mut self, days: u64) -> Result<(), Refusal> {
                        let $this = self;
                        let days = days.to_string();
                        retention_ms(Some(&days))?;
                        set_config(&mut $wrap, RETENTION, &days)
                    }
                }
            )*
        };
    }

    /// The cursor of the SQLite store `connection` is, read as [`Log::cursor`]
    /// reads it: what its export answers.
    #[cfg(feature = "db")]
    pub(crate) fn sqlite_cursor(connection: &rusqlite::Connection) -> Result<String, Refusal> {
        last(&mut Lite(connection)).map(cursor_of)
    }

    /// The same of a Postgres store.
    #[cfg(feature = "postgres")]
    pub(crate) fn pg_cursor(client: &mut impl postgres::GenericClient) -> Result<String, Refusal> {
        last(&mut Pg(client)).map(cursor_of)
    }

    #[cfg(feature = "db")]
    log! {
        rusqlite::Connection => |this| Lite(this),
        rusqlite::Transaction<'_> => |this| Lite(this),
    }

    #[cfg(feature = "postgres")]
    log! {
        postgres::Client => |this| Pg(this),
        postgres::Transaction<'_> => |this| Pg(this),
    }
}
