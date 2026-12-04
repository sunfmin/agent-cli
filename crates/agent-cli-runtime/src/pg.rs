//! A tool's own store on Postgres (`agent-cli help database`): one database
//! many servers share, migrated on open by the tool's ordered steps,
//! exported as JSON in the shape of the SQLite store's.

use std::{env, path::Path};

use postgres::{Client, NoTls, Transaction, types::Type};
use serde_json::{Map, Value};

use crate::{Refusal, env_name, next_step, store_failed as failed, store_url};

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
    /// `store_newer`. Steps are only ever appended.
    pub fn open(name: &str, db: Option<&Path>, steps: &[&str]) -> Result<Store, Refusal> {
        let url = Store::url(name, db)?;
        let mut client = Client::connect(&url, NoTls).map_err(failed)?;
        migrate(&mut client, steps)?;
        Ok(Store { client })
    }

    /// Which database tool `name`'s store is: `db` (its `--db`), else the
    /// environment variable `<NAME>_DB`, a Postgres connection string
    /// (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`);
    /// with neither, `no_store_url`.
    pub fn url(name: &str, db: Option<&Path>) -> Result<String, Refusal> {
        let env_db = env::var_os(env_name(name, "DB"));
        let url = store_url(name, db, env_db.as_deref().map(Path::new))?;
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
    /// "tables": {"<table>": [{"<column>": <value>}, …]}}`, the tables of
    /// its schema but `store_version`, by name, rows in the order Postgres
    /// scans them. An integer or a float is a number, a boolean a boolean,
    /// `bytea` its bytes in lowercase hex, and any other type its text.
    pub fn export(&mut self) -> Result<Value, Refusal> {
        let mut transaction = self.client.transaction().map_err(failed)?;
        let version = version(&mut transaction)?;
        let names: Vec<String> = transaction
            .query(
                "SELECT tablename::text FROM pg_tables \
                 WHERE schemaname = current_schema() AND tablename <> $1 ORDER BY tablename",
                &[&VERSION_TABLE],
            )
            .map_err(failed)?
            .iter()
            .map(|row| row.get(0))
            .collect();
        let mut tables = Map::new();
        for name in names {
            let rows = rows(&mut transaction, &name)?;
            tables.insert(name, Value::Array(rows));
        }
        Ok(serde_json::json!({ "version": version, "tables": tables }))
    }
}

/// Runs the steps the store has not, one transaction each, each taking the
/// migration lock and reading the version again first.
fn migrate(client: &mut Client, steps: &[&str]) -> Result<(), Refusal> {
    loop {
        let mut transaction = client.transaction().map_err(failed)?;
        transaction
            .execute("SELECT pg_advisory_xact_lock($1)", &[&MIGRATE_LOCK])
            .map_err(failed)?;
        transaction
            .batch_execute(&format!(
                "CREATE TABLE IF NOT EXISTS {VERSION_TABLE} (version bigint NOT NULL); \
                 INSERT INTO {VERSION_TABLE} SELECT 0 \
                 WHERE NOT EXISTS (SELECT FROM {VERSION_TABLE})"
            ))
            .map_err(failed)?;
        let version = version(&mut transaction)?;
        let Some(step) = next_step(version, steps.len())? else {
            return transaction.commit().map_err(failed);
        };
        transaction.batch_execute(steps[step]).map_err(failed)?;
        transaction
            .execute(
                &format!("UPDATE {VERSION_TABLE} SET version = $1"),
                &[&(version + 1)],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
    }
}

/// The store's version, the one row of `store_version`; 0 before the
/// first open made it.
fn version(transaction: &mut Transaction<'_>) -> Result<i64, Refusal> {
    let exists: bool = transaction
        .query_one("SELECT to_regclass($1) IS NOT NULL", &[&VERSION_TABLE])
        .map_err(failed)?
        .get(0);
    if !exists {
        return Ok(0);
    }
    let row = transaction
        .query_opt(&format!("SELECT version FROM {VERSION_TABLE}"), &[])
        .map_err(failed)?;
    Ok(row.map_or(0, |row| row.get(0)))
}

/// Every row of table `name`, each an object of its columns: a column of a
/// type [`json`] does not read is selected as its text.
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
            if read(column.type_()) {
                quoted
            } else {
                format!("{quoted}::text AS {quoted}")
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
                object.insert(column.name().to_owned(), json(row, i, column.type_())?);
            }
            Ok(Value::Object(object))
        })
        .collect()
}

/// Whether [`json`] reads a column of type `kind` as itself.
fn read(kind: &Type) -> bool {
    [
        Type::BOOL,
        Type::INT2,
        Type::INT4,
        Type::INT8,
        Type::FLOAT4,
        Type::FLOAT8,
        Type::BYTEA,
        Type::TEXT,
        Type::VARCHAR,
        Type::BPCHAR,
        Type::NAME,
    ]
    .contains(kind)
}

/// Column `i` of `row`, of type `kind`, as JSON, as the SQLite store's
/// value of it.
fn json(row: &postgres::Row, i: usize, kind: &Type) -> Result<Value, Refusal> {
    fn get<'a, T: postgres::types::FromSql<'a>>(
        row: &'a postgres::Row,
        i: usize,
    ) -> Result<Option<T>, Refusal> {
        row.try_get(i).map_err(failed)
    }
    let value = match *kind {
        Type::BOOL => get::<bool>(row, i)?.map(Value::from),
        Type::INT2 => get::<i16>(row, i)?.map(Value::from),
        Type::INT4 => get::<i32>(row, i)?.map(Value::from),
        Type::INT8 => get::<i64>(row, i)?.map(Value::from),
        Type::FLOAT4 => get::<f32>(row, i)?.map(|real| Value::from(f64::from(real))),
        Type::FLOAT8 => get::<f64>(row, i)?.map(Value::from),
        Type::BYTEA => get::<Vec<u8>>(row, i)?.map(|bytes| Value::from(hex(&bytes))),
        _ => get::<String>(row, i)?.map(Value::from),
    };
    Ok(value.unwrap_or(Value::Null))
}

/// `bytes` in lowercase hex, as the SQLite store writes a blob.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `name` as a quoted identifier.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
