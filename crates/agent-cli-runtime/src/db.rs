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
    /// `store_newer`. Steps are only ever appended. The runtime's table
    /// `changes` is migrated after the tool's, its version kept in the table
    /// `runtime_config`. With `jobs`, the
    /// runtime's own steps, its job tables, are migrated the same way after
    /// the tool's, their version kept in the table `runtime_config`; with
    /// `session`, its session tables, with `operators`, its operator
    /// tables, and with `support`, its support tables, likewise.
    pub fn open(name: &str, db: Option<&Path>, steps: &[&str]) -> Result<Store, Refusal> {
        let path = Store::path(name, db)?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory).map_err(failed)?;
        }
        let mut connection = Connection::open(&path).map_err(failed)?;
        connection.busy_timeout(BUSY).map_err(failed)?;
        wal(&connection)?;
        migrate(&mut connection, steps, Kept::UserVersion)?;
        migrate(
            &mut connection,
            crate::changes::SQLITE_STEPS,
            Kept::Config(crate::changes::VERSION),
        )?;
        #[cfg(feature = "jobs")]
        migrate(
            &mut connection,
            crate::jobs::SQLITE_STEPS,
            Kept::Config(crate::jobs::VERSION),
        )?;
        #[cfg(feature = "session")]
        migrate(
            &mut connection,
            crate::session::STEPS,
            Kept::Config(crate::session::VERSION),
        )?;
        #[cfg(feature = "operators")]
        migrate(
            &mut connection,
            crate::operator::SQLITE_STEPS,
            Kept::Config(crate::operator::VERSION),
        )?;
        #[cfg(feature = "support")]
        migrate(
            &mut connection,
            crate::support::SQLITE_STEPS,
            Kept::Config(crate::support::VERSION),
        )?;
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
        self.connection.execute_batch("BEGIN").map_err(failed)?;
        let export = self.exported();
        let end = if export.is_ok() { "COMMIT" } else { "ROLLBACK" };
        self.connection.execute_batch(end).map_err(failed)?;
        export
    }

    fn exported(&self) -> Result<Value, Refusal> {
        let version = version(&self.connection)?;
        let mut tables = Map::new();
        for name in self.tables()? {
            tables.insert(name.clone(), Value::Array(self.rows(&name)?));
        }
        let cursor = crate::changes::sqlite_cursor(&self.connection)?;
        Ok(serde_json::json!({ "version": version, "tables": tables, "cursor": cursor }))
    }

    /// The name of every table the tool made, by name.
    fn tables(&self) -> Result<Vec<String>, Refusal> {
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
/// step once.
fn migrate(connection: &mut Connection, steps: &[&str], kept: Kept) -> Result<(), Refusal> {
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
