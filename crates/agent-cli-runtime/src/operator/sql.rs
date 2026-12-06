//! The operator tables, and the one way the runtime reads and writes its
//! own tables on either store, the operators' and support's: [`Sql`], each
//! statement written once, with `$1`, `$2`… for its parameters, which
//! SQLite reads as `?1`, `?2`….

#[cfg(feature = "db")]
use std::path::PathBuf;

use crate::Refusal;

/// Where a store is: what the runtime's own tables open, one connection
/// for each read or write.
#[derive(Clone, Debug)]
pub(crate) enum Place {
    #[cfg(feature = "db")]
    Sqlite(PathBuf),
    #[cfg(feature = "postgres")]
    Postgres(String),
}

impl Place {
    /// Tool `name`'s SQLite store, found as [`crate::db::Store::open`]
    /// finds it from `db`.
    #[cfg(feature = "db")]
    pub(crate) fn sqlite(name: &str, db: Option<&std::path::Path>) -> Result<Place, Refusal> {
        Ok(Place::Sqlite(crate::db::Store::path(name, db)?))
    }

    /// Tool `name`'s Postgres store, at the connection string
    /// [`crate::pg::Store::url`] finds from `db`.
    #[cfg(feature = "postgres")]
    pub(crate) fn postgres(name: &str, db: Option<&std::path::Path>) -> Result<Place, Refusal> {
        Ok(Place::Postgres(crate::pg::Store::url(name, db)?))
    }

    /// Tool `name`'s store here, open and migrated by `steps`, then by the
    /// runtime's own: one connection, held for one read or write.
    pub(crate) fn open(&self, name: &str, steps: &[&str]) -> Result<Box<dyn Sql>, Refusal> {
        Ok(match self {
            #[cfg(feature = "db")]
            Place::Sqlite(path) => Box::new(crate::db::Store::open(name, Some(path), steps)?),
            #[cfg(feature = "postgres")]
            Place::Postgres(url) => Box::new(crate::pg::Store::open(
                name,
                Some(std::path::Path::new(url)),
                steps,
            )?),
        })
    }
}

/// The key of `runtime_config` that holds the version of the operator
/// tables' steps, each store's own.
pub(crate) const VERSION: &str = "operators.version";

/// The tables both stores take alike: credentials by the hash of their
/// token, and plans by their id.
macro_rules! common {
    () => {
        "CREATE TABLE operator_credential (
            hash text PRIMARY KEY,
            operator text NOT NULL,
            role text NOT NULL,
            issued bigint NOT NULL,
            expires bigint NOT NULL,
            revoked boolean NOT NULL DEFAULT false
        );
        CREATE INDEX operator_credential_operator ON operator_credential (operator);
        CREATE TABLE operator_plan (
            id text PRIMARY KEY,
            operator text NOT NULL,
            command text NOT NULL,
            request text NOT NULL,
            plan text NOT NULL,
            expires bigint NOT NULL,
            used boolean NOT NULL DEFAULT false
        );
        CREATE INDEX operator_plan_expires ON operator_plan (expires);"
    };
}

/// The audit's columns after its id.
macro_rules! audit {
    () => {
        "at bigint NOT NULL,
            operator text NOT NULL,
            role text NOT NULL,
            ai_session text,
            command text NOT NULL,
            request text NOT NULL,
            answer text NOT NULL,
            plan text
        );"
    };
}

/// The step, on either store, that marks each audit row whose answer was
/// revealed whole, its personal fields unmasked: none before it was.
const REVEALED: &str =
    "ALTER TABLE operator_audit ADD COLUMN revealed boolean NOT NULL DEFAULT false;";

/// The runtime's own migration steps of the operator tables on SQLite, run
/// after the tool's on every open: the audit refuses every update and
/// delete, so its rowid id is never reused, with no AUTOINCREMENT. Only
/// ever appended.
#[cfg(feature = "db")]
pub(crate) const SQLITE_STEPS: &[&str] = &[
    concat!(
        common!(),
        "
    CREATE TABLE operator_audit (
        id INTEGER PRIMARY KEY,
        ",
        audit!(),
        "
    CREATE TRIGGER operator_audit_no_update BEFORE UPDATE ON operator_audit
    BEGIN SELECT RAISE(ABORT, 'operator_audit is only ever appended to'); END;
    CREATE TRIGGER operator_audit_no_delete BEFORE DELETE ON operator_audit
    BEGIN SELECT RAISE(ABORT, 'operator_audit is only ever appended to'); END;"
    ),
    REVEALED,
];

/// The same on Postgres: the audit refuses every update, delete and
/// truncate.
#[cfg(feature = "postgres")]
pub(crate) const POSTGRES_STEPS: &[&str] = &[
    concat!(
        common!(),
        "
    CREATE TABLE operator_audit (
        id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        ",
        audit!(),
        "
    CREATE FUNCTION operator_audit_appended_only() RETURNS trigger LANGUAGE plpgsql AS
    $$ BEGIN RAISE EXCEPTION 'operator_audit is only ever appended to'; END $$;
    CREATE TRIGGER operator_audit_appended_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON operator_audit
    FOR EACH STATEMENT EXECUTE FUNCTION operator_audit_appended_only();"
    ),
    REVEALED,
];

/// A statement's parameter.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Param<'a> {
    Text(&'a str),
    Maybe(Option<&'a str>),
    Int(i64),
    Bool(bool),
    #[cfg_attr(not(feature = "support"), allow(dead_code))]
    Bytes(&'a [u8]),
}

/// One row read, its columns by index, each through the driver's own typed
/// getter: the runtime's own tables, so a column is always of the type
/// asked.
pub(crate) trait Got {
    fn text(&self, column: usize) -> String;
    fn maybe(&self, column: usize) -> Option<String>;
    fn int(&self, column: usize) -> i64;
    #[cfg_attr(not(feature = "support"), allow(dead_code))]
    fn maybe_int(&self, column: usize) -> Option<i64>;
    fn bool(&self, column: usize) -> bool;
    #[cfg_attr(not(feature = "support"), allow(dead_code))]
    fn bytes(&self, column: usize) -> Vec<u8>;
}

/// One open store, read and written one statement at a time, or several
/// in one transaction, between [`Sql::begin`] and [`Sql::end`].
pub(crate) trait Sql {
    /// Begins a transaction that takes the store's write lock at once, so
    /// no other write comes between its reads and its writes.
    #[cfg_attr(not(feature = "support"), allow(dead_code))]
    fn begin(&mut self) -> Result<(), Refusal>;
    /// Ends the transaction: commits it, or rolls it back.
    #[cfg_attr(not(feature = "support"), allow(dead_code))]
    fn end(&mut self, commit: bool) -> Result<(), Refusal>;
    /// The connection itself, inside its transaction, for a tool's own
    /// writes beside the runtime's.
    #[cfg(feature = "support")]
    fn tx(&mut self) -> crate::support::Tx<'_>;
    /// Runs `sql`, a write: how many rows it changed.
    fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal>;
    /// Runs `sql`, a read, handing `each` its rows in order.
    fn read(
        &mut self,
        sql: &str,
        params: &[Param<'_>],
        each: &mut dyn FnMut(&dyn Got),
    ) -> Result<(), Refusal>;
}

/// The rows `sql` reads from `store`, each decoded by `decode`.
pub(crate) fn rows<T>(
    store: &mut dyn Sql,
    sql: &str,
    params: &[Param<'_>],
    decode: impl Fn(&dyn Got) -> T,
) -> Result<Vec<T>, Refusal> {
    let mut rows = Vec::new();
    store.read(sql, params, &mut |row| rows.push(decode(row)))?;
    Ok(rows)
}

#[cfg(feature = "db")]
mod sqlite {
    use rusqlite::types::{ToSqlOutput, Value, ValueRef};

    use super::{Got, Param, Sql};
    use crate::{Refusal, db::Store, store_failed as failed};

    impl rusqlite::ToSql for Param<'_> {
        fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
            Ok(match self {
                Param::Text(text) | Param::Maybe(Some(text)) => {
                    ToSqlOutput::Borrowed(ValueRef::Text(text.as_bytes()))
                }
                Param::Maybe(None) => ToSqlOutput::Owned(Value::Null),
                Param::Int(int) => ToSqlOutput::Owned(Value::Integer(*int)),
                Param::Bool(bool) => ToSqlOutput::Owned(Value::Integer(i64::from(*bool))),
                Param::Bytes(bytes) => ToSqlOutput::Borrowed(ValueRef::Blob(bytes)),
            })
        }
    }

    impl Sql for Store {
        fn begin(&mut self) -> Result<(), Refusal> {
            self.connection()
                .execute_batch("BEGIN IMMEDIATE")
                .map_err(failed)
        }

        fn end(&mut self, commit: bool) -> Result<(), Refusal> {
            let end = if commit { "COMMIT" } else { "ROLLBACK" };
            self.connection().execute_batch(end).map_err(failed)
        }

        #[cfg(feature = "support")]
        fn tx(&mut self) -> crate::support::Tx<'_> {
            crate::support::Tx::Sqlite(self.connection())
        }

        fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal> {
            let sql = sql.replace('$', "?");
            let changed = self
                .connection()
                .execute(&sql, rusqlite::params_from_iter(params))
                .map_err(failed)?;
            Ok(u64::try_from(changed).unwrap_or(0))
        }

        fn read(
            &mut self,
            sql: &str,
            params: &[Param<'_>],
            each: &mut dyn FnMut(&dyn Got),
        ) -> Result<(), Refusal> {
            let sql = sql.replace('$', "?");
            let connection = self.connection();
            let mut statement = connection.prepare(&sql).map_err(failed)?;
            let mut rows = statement
                .query(rusqlite::params_from_iter(params))
                .map_err(failed)?;
            while let Some(row) = rows.next().map_err(failed)? {
                each(row);
            }
            Ok(())
        }
    }

    impl Got for rusqlite::Row<'_> {
        fn text(&self, column: usize) -> String {
            self.get(column).unwrap_or_default()
        }

        fn maybe(&self, column: usize) -> Option<String> {
            self.get(column).unwrap_or_default()
        }

        fn int(&self, column: usize) -> i64 {
            self.get(column).unwrap_or_default()
        }

        fn maybe_int(&self, column: usize) -> Option<i64> {
            self.get(column).unwrap_or_default()
        }

        fn bool(&self, column: usize) -> bool {
            self.get(column).unwrap_or_default()
        }

        fn bytes(&self, column: usize) -> Vec<u8> {
            self.get(column).unwrap_or_default()
        }
    }
}

#[cfg(feature = "postgres")]
mod postgres {
    use postgres::types::ToSql;

    use super::{Got, Param, Sql};
    use crate::{Refusal, pg::Store, store_failed as failed};

    /// `params` as the client binds them.
    fn bound<'a>(params: &'a [Param<'a>]) -> Vec<&'a (dyn ToSql + Sync)> {
        params
            .iter()
            .map(|param| -> &(dyn ToSql + Sync) {
                match param {
                    Param::Text(text) => text,
                    Param::Maybe(maybe) => maybe,
                    Param::Int(int) => int,
                    Param::Bool(bool) => bool,
                    Param::Bytes(bytes) => bytes,
                }
            })
            .collect()
    }

    impl Sql for Store {
        fn begin(&mut self) -> Result<(), Refusal> {
            self.client().batch_execute("BEGIN").map_err(failed)
        }

        fn end(&mut self, commit: bool) -> Result<(), Refusal> {
            let end = if commit { "COMMIT" } else { "ROLLBACK" };
            self.client().batch_execute(end).map_err(failed)
        }

        #[cfg(feature = "support")]
        fn tx(&mut self) -> crate::support::Tx<'_> {
            crate::support::Tx::Postgres(self.client())
        }

        fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal> {
            self.client().execute(sql, &bound(params)).map_err(failed)
        }

        fn read(
            &mut self,
            sql: &str,
            params: &[Param<'_>],
            each: &mut dyn FnMut(&dyn Got),
        ) -> Result<(), Refusal> {
            for row in self.client().query(sql, &bound(params)).map_err(failed)? {
                each(&row);
            }
            Ok(())
        }
    }

    impl Got for postgres::Row {
        fn text(&self, column: usize) -> String {
            self.try_get(column).unwrap_or_default()
        }

        fn maybe(&self, column: usize) -> Option<String> {
            self.try_get(column).unwrap_or_default()
        }

        fn int(&self, column: usize) -> i64 {
            self.try_get(column).unwrap_or_default()
        }

        fn maybe_int(&self, column: usize) -> Option<i64> {
            self.try_get(column).unwrap_or_default()
        }

        fn bool(&self, column: usize) -> bool {
            self.try_get(column).unwrap_or_default()
        }

        fn bytes(&self, column: usize) -> Vec<u8> {
            self.try_get(column).unwrap_or_default()
        }
    }
}
