//! A tool's own SQLite store (`agent-cli help database`): one file, WAL,
//! migrated on open by the tool's ordered steps, exported as JSON.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use rusqlite::{Connection, ErrorCode, OptionalExtension, TransactionBehavior, types::ValueRef};
use serde_json::{Map, Value};

pub(crate) use crate::store_failed as failed;
use crate::{Db, Refusal, hex, next_step, places, store_path};

/// How long a write waits for another process's write to end.
const BUSY: Duration = Duration::from_secs(5);

/// A tool's store, open and at the version of its last migration step.
/// Open it once per request; hold it no longer.
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens tool `name`'s store at [`Store::path`], creating it and its
    /// directory when missing, and migrates it: `steps[i]`, SQL, takes it
    /// from version `i` to `i + 1` (SQLite's `user_version`), each step and
    /// its version in one transaction, so a kill leaves it at one version or
    /// the next and the next open goes on. A store already at the last
    /// step's version is not written; one past it is refused,
    /// `store_newer`. Steps are only ever appended. The runtime's own steps
    /// ([`RUNTIME`]) are migrated after the tool's, each list's version kept
    /// in the table `runtime_config`, whose rows a delete is refused.
    pub fn open(name: &str, db: Option<&Path>, steps: &[&str]) -> Result<Store, Refusal> {
        let path = Store::path(name, db)?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory).map_err(failed)?;
        }
        let mut connection = Connection::open(&path).map_err(failed)?;
        connection.busy_timeout(BUSY).map_err(failed)?;
        wal(&connection)?;
        migrate(&mut connection, steps, Kept::UserVersion)?;
        for (steps, key) in RUNTIME {
            migrate(&mut connection, steps, Kept::Config(key))?;
        }
        Ok(Store { connection })
    }

    /// Where tool `name`'s store is, `db` its `--db`, as `agent_help::Db`'s
    /// help says: read from this process's environment and decided by
    /// [`store_path`].
    pub fn path(name: &str, db: Option<&Path>) -> Result<PathBuf, Refusal> {
        let db = Db {
            db: db.map(Path::to_path_buf),
        };
        store_path(name, &db, &places(name))
    }

    /// The connection, for the tool's own reads and writes: a write is one
    /// transaction.
    pub fn connection(&mut self) -> &mut Connection {
        &mut self.connection
    }

    /// The whole store as JSON: `{"version": <user_version>, "tables":
    /// {"<table>": [{"<column>": <value>}, …]}, "cursor": "<cursor>"}`,
    /// tables by name, rows in the order SQLite scans them, read in one
    /// transaction with the cursor of its changes (`changes --since` it
    /// answers what came after). A blob is its bytes in lowercase hex.
    pub fn export(&self) -> Result<Value, Refusal> {
        let mut transaction = self.connection.unchecked_transaction().map_err(failed)?;
        let version = version(&self.connection)?;
        let mut tables = Map::new();
        for name in self.every_table()? {
            tables.insert(name.clone(), Value::Array(self.rows(&name)?));
        }
        let cursor = crate::changes::Log::cursor(&mut transaction)?;
        Ok(serde_json::json!({ "version": version, "tables": tables, "cursor": cursor }))
    }

    /// The name of every table the tool's own steps made, by name: the
    /// store's tables but [`Store::runtime_tables`].
    pub fn tables(&self) -> Result<Vec<String>, Refusal> {
        Ok(crate::split(self.every_table()?, &["runtime_config"], RUNTIME).0)
    }

    /// The name of every table a tool's "delete all the user's data" (a
    /// wipe) deletes the rows of, by name: [`Store::tables`], and `changes`
    /// alone of the runtime's (`agent-cli help database`, "The runtime's
    /// tables").
    pub fn wiped_tables(&self) -> Result<Vec<String>, Refusal> {
        Ok(crate::wiped(
            self.every_table()?,
            &["runtime_config"],
            RUNTIME,
            crate::changes::SQLITE_STEPS,
        ))
    }

    /// The name of every table of the runtime's the store holds, by name:
    /// `runtime_config`, and those its steps for this build's features
    /// make (`changes`, and the tables of jobs, sessions, operators and
    /// support).
    pub fn runtime_tables(&self) -> Result<Vec<String>, Refusal> {
        Ok(crate::split(self.every_table()?, &["runtime_config"], RUNTIME).1)
    }

    /// The name of every table of the store, by name.
    fn every_table(&self) -> Result<Vec<String>, Refusal> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT name FROM sqlite_schema \
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .map_err(failed)?;
        let names = statement
            .query_map([], |row| row.get(0))
            .map_err(failed)?
            .collect::<Result<_, _>>()
            .map_err(failed)?;
        Ok(names)
    }

    /// Every row of table `name`, each an object of its columns.
    fn rows(&self, name: &str) -> Result<Vec<Value>, Refusal> {
        let sql = format!("SELECT * FROM \"{}\"", name.replace('"', "\"\""));
        let mut statement = self.connection.prepare(&sql).map_err(failed)?;
        let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let rows = statement
            .query_map([], |row| {
                let mut object = Map::new();
                for (i, column) in columns.iter().enumerate() {
                    object.insert(column.clone(), json(row.get_ref(i)?));
                }
                Ok(Value::Object(object))
            })
            .map_err(failed)?
            .collect::<Result<_, _>>()
            .map_err(failed)?;
        Ok(rows)
    }
}

/// The runtime's own steps, each list and the key of `runtime_config` that
/// keeps its version, migrated in this order after the tool's: the one home
/// of which tables are the runtime's.
const RUNTIME: &[(&[&str], &str)] = &[
    (KEPT_STEPS, crate::KEPT_VERSION),
    (crate::changes::SQLITE_STEPS, crate::changes::VERSION),
    #[cfg(feature = "jobs")]
    (crate::jobs::SQLITE_STEPS, crate::jobs::VERSION),
    #[cfg(feature = "session")]
    (crate::session::STEPS, crate::session::VERSION),
    #[cfg(feature = "operators")]
    (crate::operator::SQLITE_STEPS, crate::operator::VERSION),
    #[cfg(feature = "support")]
    (crate::support::SQLITE_STEPS, crate::support::VERSION),
];

/// The guard of `runtime_config`: a delete of its rows is refused, since a
/// store whose versions were deleted would migrate the runtime's tables
/// again over the ones it holds. The runtime itself only inserts and
/// replaces them, which fires no delete trigger.
const KEPT_STEPS: &[&str] = &["CREATE TRIGGER runtime_config_kept BEFORE DELETE ON runtime_config
    BEGIN
        SELECT RAISE(ABORT, 'runtime_config is the runtime''s: a tool never deletes its rows (agent-cli help database)');
    END;"];

/// Puts the store in WAL. SQLite answers a connection that changes the
/// journal mode while another holds the file busy at once, without waiting
/// on the busy timeout, so a store not yet made, opened by many at once,
/// would refuse all but one: each waits its turn here instead, up to
/// [`BUSY`].
fn wal(connection: &Connection) -> Result<(), Refusal> {
    let start = Instant::now();
    loop {
        match connection.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())) {
            Err(error)
                if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && start.elapsed() < BUSY =>
            {
                thread::sleep(Duration::from_millis(1));
            }
            done => return done.map_err(failed),
        }
    }
}

/// Where a list of steps keeps the store's version of it.
#[derive(Clone, Copy)]
enum Kept {
    /// SQLite's `user_version`: the tool's own steps.
    UserVersion,
    /// The row of `runtime_config` with this key: the runtime's.
    Config(&'static str),
}

impl Kept {
    /// The version, read with no lock and nothing made: none when its table
    /// or row is missing.
    fn peek(self, connection: &Connection) -> Option<i64> {
        match self {
            Kept::UserVersion => version(connection).ok(),
            Kept::Config(key) => config(connection, key).ok()??.parse().ok(),
        }
    }

    fn read(self, connection: &Connection) -> Result<i64, Refusal> {
        match self {
            Kept::UserVersion => version(connection),
            Kept::Config(key) => {
                connection
                    .execute_batch(
                        "CREATE TABLE IF NOT EXISTS runtime_config \
                         (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
                    )
                    .map_err(failed)?;
                Ok(config(connection, key)?
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0))
            }
        }
    }

    fn write(self, connection: &Connection, version: i64) -> Result<(), Refusal> {
        match self {
            Kept::UserVersion => connection
                .pragma_update(None, "user_version", version)
                .map_err(failed),
            Kept::Config(key) => set_config(connection, key, &version.to_string()),
        }
    }
}

/// The value of `key` in the runtime's table `runtime_config`.
pub(crate) fn config(connection: &Connection, key: &str) -> Result<Option<String>, Refusal> {
    connection
        .query_row(
            "SELECT value FROM runtime_config WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)
}

/// Sets `key` to `value` in the runtime's table `runtime_config`.
pub(crate) fn set_config(connection: &Connection, key: &str, value: &str) -> Result<(), Refusal> {
    connection
        .execute(
            "INSERT OR REPLACE INTO runtime_config (key, value) VALUES (?1, ?2)",
            (key, value),
        )
        .map(|_| ())
        .map_err(failed)
}

/// Runs the steps the store has not, one transaction each, reading its
/// version again inside each, so two processes opening it at once run each
/// step once. A store already at the last step's version is only read,
/// under no lock: an open never queues behind other processes' writes.
fn migrate(connection: &mut Connection, steps: &[&str], kept: Kept) -> Result<(), Refusal> {
    if kept.peek(connection) == i64::try_from(steps.len()).ok() {
        return Ok(());
    }
    loop {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let version = kept.read(&transaction)?;
        let Some(step) = next_step(version, steps.len())? else {
            return Ok(());
        };
        transaction.execute_batch(steps[step]).map_err(failed)?;
        kept.write(&transaction, version + 1)?;
        transaction.commit().map_err(failed)?;
    }
}

/// The store's version, SQLite's `user_version`.
fn version(connection: &Connection) -> Result<i64, Refusal> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(failed)
}

/// A value of SQLite's as JSON.
fn json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(integer) => Value::from(integer),
        ValueRef::Real(real) => Value::from(real),
        ValueRef::Text(text) => Value::from(String::from_utf8_lossy(text)),
        ValueRef::Blob(bytes) => Value::from(hex(bytes)),
    }
}
