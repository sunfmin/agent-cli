//! A tool's own store on Postgres (`agent-cli help database`): one database
//! many servers share, migrated on open by the tool's ordered steps,
//! exported as JSON in the shape of the SQLite store's.

use std::path::Path;

use postgres::{Client, GenericClient, NoTls, Row, Transaction, types::Type};
use serde_json::{Map, Value};

use crate::{Db, Refusal, hex, next_step, places, store_failed as failed, store_url};

/// The table that holds the store's version, its one row: the tool's own
/// tables are every other table of its schema.
const VERSION_TABLE: &str = "store_version";

/// The key of the advisory lock a migration step takes first, so processes
/// that open the store at once run each step once.
const MIGRATE_LOCK: i64 = 0x6167_656e_7463_6c69;

/// A tool's Postgres store, open and at the version of its last migration
/// step. Open it once per request; hold it no longer.
pub struct Store {
    client: Client,
}

impl Store {
    /// Connects to tool `name`'s store at [`Store::url`] and migrates it:
    /// `steps[i]`, SQL, takes it from version `i` to `i + 1`, kept in the
    /// one row of the table `store_version`. Each step and its version are
    /// one transaction that first takes a transaction-scoped advisory lock
    /// (`pg_advisory_xact_lock`) and reads the version again, so processes
    /// that open it at once wait their turn and run each step once, and a
    /// kill leaves it at one version or the next. A store already at the
    /// last step's version is not written; one past it is refused,
    /// `store_newer`. Steps are only ever appended. The runtime's own steps
    /// ([`RUNTIME`]) are migrated after the tool's, each list's version kept
    /// in the table `runtime_config`; a delete or truncate of its rows, or of
    /// `store_version`'s, is refused.
    pub fn open(name: &str, db: Option<&Path>, steps: &[&str]) -> Result<Store, Refusal> {
        let url = Store::url(name, db)?;
        let mut client = Client::connect(&url, NoTls).map_err(failed)?;
        migrate(&mut client, steps, Kept::StoreVersion)?;
        for (steps, key) in RUNTIME {
            migrate(&mut client, steps, Kept::Config(key))?;
        }
        Ok(Store { client })
    }

    /// Which database tool `name`'s store is: `db` (its `--db`), else the
    /// environment variable `<NAME>_DB`, a Postgres connection string
    /// (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`);
    /// with neither, `no_store_url`.
    pub fn url(name: &str, db: Option<&Path>) -> Result<String, Refusal> {
        let db = Db {
            db: db.map(Path::to_path_buf),
        };
        let url = store_url(name, &db, &places(name))?;
        url.into_os_string()
            .into_string()
            .map_err(|url| failed(format!("{} is not UTF-8", url.to_string_lossy())))
    }

    /// The client, for the tool's own reads and writes: a write is one
    /// transaction, `client().transaction()`, and one that reads first
    /// takes its rows' locks first (`SELECT … FOR UPDATE`).
    pub fn client(&mut self) -> &mut Client {
        &mut self.client
    }

    /// The whole store as JSON, as the SQLite store's: `{"version": <n>,
    /// "tables": {"<table>": [{"<column>": <value>}, …]}, "cursor": "<cursor>"}`,
    /// the tables of its schema but `store_version`, by name, rows in the
    /// order Postgres scans them, read in one `REPEATABLE READ` transaction
    /// with the cursor of its changes. An integer or a float is a number, a boolean a boolean,
    /// `bytea` its bytes in lowercase hex, and any other type its text.
    pub fn export(&mut self) -> Result<Value, Refusal> {
        let mut transaction = self.snapshot()?;
        let version = version(&mut transaction)?;
        let mut tables = Map::new();
        for name in every_table(&mut transaction)? {
            if name == VERSION_TABLE {
                continue;
            }
            let rows = rows(&mut transaction, &name)?;
            tables.insert(name, Value::Array(rows));
        }
        let cursor = crate::changes::Log::cursor(&mut transaction)?;
        Ok(serde_json::json!({ "version": version, "tables": tables, "cursor": cursor }))
    }

    /// The name of every table the tool's own steps made, by name: the
    /// tables of its schema but [`Store::runtime_tables`]. A tool's "delete
    /// all the user's data" deletes the rows of these, and of `changes`
    /// alone of the runtime's (`agent-cli help database`, "The runtime's
    /// tables").
    pub fn tables(&mut self) -> Result<Vec<String>, Refusal> {
        let runtime = runtime_tables();
        Ok(every_table(&mut self.client)?
            .into_iter()
            .filter(|name| !runtime.contains(&name.as_str()))
            .collect())
    }

    /// The name of every table of the runtime's the store holds, by name:
    /// `runtime_config`, `store_version`, and those its steps for this
    /// build's features make (`changes`, and the tables of jobs, sessions,
    /// operators and support).
    pub fn runtime_tables(&mut self) -> Result<Vec<String>, Refusal> {
        let runtime = runtime_tables();
        Ok(every_table(&mut self.client)?
            .into_iter()
            .filter(|name| runtime.contains(&name.as_str()))
            .collect())
    }

    /// A read-only `REPEATABLE READ` transaction: one snapshot for every
    /// statement of a read, its data and its cursor alike.
    pub fn snapshot(&mut self) -> Result<postgres::Transaction<'_>, Refusal> {
        self.client
            .build_transaction()
            .isolation_level(postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .map_err(failed)
    }
}

/// The runtime's own steps, each list and the key of `runtime_config` that
/// keeps its version, migrated in this order after the tool's: the one home
/// of which tables are the runtime's.
const RUNTIME: &[(&[&str], &str)] = &[
    (KEPT_STEPS, crate::KEPT_VERSION),
    (crate::changes::POSTGRES_STEPS, crate::changes::VERSION),
    #[cfg(feature = "jobs")]
    (crate::jobs::POSTGRES_STEPS, crate::jobs::VERSION),
    #[cfg(feature = "session")]
    (crate::session::STEPS, crate::session::VERSION),
    #[cfg(feature = "operators")]
    (crate::operator::POSTGRES_STEPS, crate::operator::VERSION),
    #[cfg(feature = "support")]
    (crate::support::POSTGRES_STEPS, crate::support::VERSION),
];

/// The guard of the tables of the store's versions, `runtime_config` and
/// `store_version`: a delete or truncate of their rows is refused, since a
/// store whose versions were deleted would migrate its tables again over
/// the ones it holds. The runtime itself only inserts and updates them.
const KEPT_STEPS: &[&str] = &["CREATE FUNCTION runtime_kept() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
        RAISE EXCEPTION '% is the runtime''s: a tool never deletes its rows (agent-cli help database)', TG_TABLE_NAME;
    END $$;
    CREATE TRIGGER runtime_config_kept BEFORE DELETE OR TRUNCATE ON runtime_config
        FOR EACH STATEMENT EXECUTE FUNCTION runtime_kept();
    CREATE TRIGGER store_version_kept BEFORE DELETE OR TRUNCATE ON store_version
        FOR EACH STATEMENT EXECUTE FUNCTION runtime_kept();"];

/// The names of the runtime's tables, whether the store holds them or not.
fn runtime_tables() -> Vec<&'static str> {
    let mut names = vec!["runtime_config", VERSION_TABLE];
    for (steps, _) in RUNTIME {
        names.extend(crate::made(steps));
    }
    names
}

/// The name of every table of the store's schema, by name.
fn every_table(client: &mut impl GenericClient) -> Result<Vec<String>, Refusal> {
    let names = client
        .query(
            "SELECT tablename::text FROM pg_tables \
             WHERE schemaname = current_schema() ORDER BY tablename",
            &[],
        )
        .map_err(failed)?;
    Ok(names.iter().map(|row| row.get(0)).collect())
}

/// Runs the steps the store has not, one transaction each, each taking the
/// migration lock and reading the version again first. A store already at
/// the last step is read so without the lock, which every open would
/// otherwise wait in line for.
fn migrate(client: &mut Client, steps: &[&str], kept: Kept) -> Result<(), Refusal> {
    if kept.peek(client) == i64::try_from(steps.len()).ok() {
        return Ok(());
    }
    loop {
        let mut transaction = client.transaction().map_err(failed)?;
        transaction
            .execute("SELECT pg_advisory_xact_lock($1)", &[&MIGRATE_LOCK])
            .map_err(failed)?;
        let version = kept.read(&mut transaction)?;
        let Some(step) = next_step(version, steps.len())? else {
            return transaction.commit().map_err(failed);
        };
        transaction.batch_execute(steps[step]).map_err(failed)?;
        kept.write(&mut transaction, version + 1)?;
        transaction.commit().map_err(failed)?;
    }
}

/// Where a list of steps keeps the store's version of it.
#[derive(Clone, Copy)]
enum Kept {
    /// The one row of `store_version`: the tool's own steps.
    StoreVersion,
    /// The row of `runtime_config` with this key: the runtime's.
    Config(&'static str),
}

impl Kept {
    /// The version, read with no lock and nothing made: none when its table
    /// or row is missing.
    fn peek(self, client: &mut Client) -> Option<i64> {
        match self {
            Kept::StoreVersion => client
                .query_one(&format!("SELECT version FROM {VERSION_TABLE}"), &[])
                .ok()
                .map(|row| row.get(0)),
            Kept::Config(key) => config(client, key).ok()??.parse().ok(),
        }
    }

    /// The version, its table made first when missing.
    fn read(self, transaction: &mut Transaction<'_>) -> Result<i64, Refusal> {
        match self {
            Kept::StoreVersion => {
                transaction
                    .batch_execute(&format!(
                        "CREATE TABLE IF NOT EXISTS {VERSION_TABLE} (version bigint NOT NULL); \
                         INSERT INTO {VERSION_TABLE} SELECT 0 \
                         WHERE NOT EXISTS (SELECT FROM {VERSION_TABLE})"
                    ))
                    .map_err(failed)?;
                version(transaction)
            }
            Kept::Config(key) => {
                transaction
                    .batch_execute(
                        "CREATE TABLE IF NOT EXISTS runtime_config \
                         (key text PRIMARY KEY, value text NOT NULL)",
                    )
                    .map_err(failed)?;
                Ok(config(transaction, key)?
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0))
            }
        }
    }

    fn write(self, transaction: &mut Transaction<'_>, version: i64) -> Result<(), Refusal> {
        match self {
            Kept::StoreVersion => transaction
                .execute(
                    &format!("UPDATE {VERSION_TABLE} SET version = $1"),
                    &[&version],
                )
                .map(|_| ())
                .map_err(failed),
            Kept::Config(key) => set_config(transaction, key, &version.to_string()),
        }
    }
}

/// The value of `key` in the runtime's table `runtime_config`.
pub(crate) fn config(
    client: &mut impl GenericClient,
    key: &str,
) -> Result<Option<String>, Refusal> {
    client
        .query_opt("SELECT value FROM runtime_config WHERE key = $1", &[&key])
        .map(|row| row.map(|row| row.get(0)))
        .map_err(failed)
}

/// Sets `key` to `value` in the runtime's table `runtime_config`.
pub(crate) fn set_config(
    client: &mut impl GenericClient,
    key: &str,
    value: &str,
) -> Result<(), Refusal> {
    client
        .execute(
            "INSERT INTO runtime_config (key, value) VALUES ($1, $2) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            &[&key, &value],
        )
        .map(|_| ())
        .map_err(failed)
}

/// The store's version, the one row of `store_version`, which [`migrate`]
/// makes before it reads it.
fn version(transaction: &mut Transaction<'_>) -> Result<i64, Refusal> {
    transaction
        .query_one(&format!("SELECT version FROM {VERSION_TABLE}"), &[])
        .map(|row| row.get(0))
        .map_err(failed)
}

/// Every row of table `name`, each an object of its columns: a column of a
/// type with no [`decoder`] is selected as its text.
fn rows(transaction: &mut Transaction<'_>, name: &str) -> Result<Vec<Value>, Refusal> {
    let table = quoted(name);
    let probe = transaction
        .prepare(&format!("SELECT * FROM {table}"))
        .map_err(failed)?;
    let select = probe
        .columns()
        .iter()
        .map(|column| {
            let quoted = quoted(column.name());
            match decoder(column.type_()) {
                Some(_) => quoted,
                None => format!("{quoted}::text AS {quoted}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let rows = transaction
        .query(&format!("SELECT {select} FROM {table}"), &[])
        .map_err(failed)?;
    rows.iter()
        .map(|row| {
            let mut object = Map::new();
            for (i, column) in row.columns().iter().enumerate() {
                let decode = decoder(column.type_()).unwrap_or(text);
                let value = decode(row, i).map_err(failed)?;
                object.insert(column.name().to_owned(), value.unwrap_or(Value::Null));
            }
            Ok(Value::Object(object))
        })
        .collect()
}

/// Reads column `i` of a row as JSON, `None` for SQL's null.
type Decoder = fn(&Row, usize) -> Result<Option<Value>, postgres::Error>;

/// How a column of type `kind` is read, as the SQLite store's value of it:
/// none for a type read as its text.
fn decoder(kind: &Type) -> Option<Decoder> {
    let decode: Decoder = match *kind {
        Type::BOOL => |row: &Row, i| Ok(row.try_get::<_, Option<bool>>(i)?.map(Value::from)),
        Type::INT2 => |row: &Row, i| Ok(row.try_get::<_, Option<i16>>(i)?.map(Value::from)),
        Type::INT4 => |row: &Row, i| Ok(row.try_get::<_, Option<i32>>(i)?.map(Value::from)),
        Type::INT8 => |row: &Row, i| Ok(row.try_get::<_, Option<i64>>(i)?.map(Value::from)),
        Type::FLOAT4 => |row: &Row, i| {
            Ok(row
                .try_get::<_, Option<f32>>(i)?
                .map(|real| Value::from(f64::from(real))))
        },
        Type::FLOAT8 => |row: &Row, i| Ok(row.try_get::<_, Option<f64>>(i)?.map(Value::from)),
        Type::BYTEA => |row: &Row, i| {
            Ok(row
                .try_get::<_, Option<Vec<u8>>>(i)?
                .map(|bytes| Value::from(hex(&bytes))))
        },
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => text,
        _ => return None,
    };
    Some(decode)
}

/// A text column's value.
fn text(row: &Row, i: usize) -> Result<Option<Value>, postgres::Error> {
    Ok(row.try_get::<_, Option<String>>(i)?.map(Value::from))
}

/// `name` as a quoted identifier.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
