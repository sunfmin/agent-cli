//! The operator tables, and the one way the runtime reads and writes them
//! on either store: [`Sql`], each statement written once, with `$1`, `$2`…
//! for its parameters, which SQLite reads as `?1`, `?2`….

use crate::Refusal;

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

/// The runtime's own migration steps of the operator tables on SQLite, run
/// after the tool's on every open: the audit refuses every update and
/// delete, so its rowid id is never reused, with no AUTOINCREMENT. Only
/// ever appended.
#[cfg(feature = "db")]
pub(crate) const SQLITE_STEPS: &[&str] = &[concat!(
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
)];

/// The same on Postgres: the audit refuses every update, delete and
/// truncate.
#[cfg(feature = "postgres")]
pub(crate) const POSTGRES_STEPS: &[&str] = &[concat!(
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
)];

/// A statement's parameter.
#[derive(Clone, Copy, Debug)]
pub(super) enum Param<'a> {
    Text(&'a str),
    Maybe(Option<&'a str>),
    Int(i64),
}

/// A column's value read: a boolean is an [`Cell::Int`], 0 or 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Cell {
    Text(String),
    Int(i64),
    Null,
}

impl Cell {
    pub(super) fn text(&self) -> String {
        match self {
            Cell::Text(text) => text.clone(),
            Cell::Int(int) => int.to_string(),
            Cell::Null => String::new(),
        }
    }

    pub(super) fn maybe(&self) -> Option<String> {
        match self {
            Cell::Null => None,
            cell => Some(cell.text()),
        }
    }

    pub(super) fn int(&self) -> i64 {
        match self {
            Cell::Int(int) => *int,
            _ => 0,
        }
    }

    pub(super) fn bool(&self) -> bool {
        self.int() != 0
    }
}

/// One open store, read and written one statement at a time.
pub(super) trait Sql {
    /// Runs `sql`, a write: how many rows it changed.
    fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal>;
    /// Runs `sql`, a read: its rows, each its columns in order.
    fn read(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Vec<Cell>>, Refusal>;
}

#[cfg(feature = "db")]
mod sqlite {
    use rusqlite::types::{ToSqlOutput, Value, ValueRef};

    use super::{Cell, Param, Sql};
    use crate::{Refusal, db::Store, store_failed as failed};

    impl rusqlite::ToSql for Param<'_> {
        fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
            Ok(match self {
                Param::Text(text) | Param::Maybe(Some(text)) => {
                    ToSqlOutput::Borrowed(ValueRef::Text(text.as_bytes()))
                }
                Param::Maybe(None) => ToSqlOutput::Owned(Value::Null),
                Param::Int(int) => ToSqlOutput::Owned(Value::Integer(*int)),
            })
        }
    }

    impl Sql for Store {
        fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal> {
            let sql = sql.replace('$', "?");
            let changed = self
                .connection()
                .execute(&sql, rusqlite::params_from_iter(params))
                .map_err(failed)?;
            Ok(u64::try_from(changed).unwrap_or(0))
        }

        fn read(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Vec<Cell>>, Refusal> {
            let sql = sql.replace('$', "?");
            let connection = self.connection();
            let mut statement = connection.prepare(&sql).map_err(failed)?;
            let columns = statement.column_count();
            let rows = statement
                .query_map(rusqlite::params_from_iter(params), |row| {
                    (0..columns)
                        .map(|column| {
                            Ok(match row.get_ref(column)? {
                                ValueRef::Integer(int) => Cell::Int(int),
                                ValueRef::Text(text) => {
                                    Cell::Text(String::from_utf8_lossy(text).into_owned())
                                }
                                _ => Cell::Null,
                            })
                        })
                        .collect::<rusqlite::Result<Vec<Cell>>>()
                })
                .map_err(failed)?;
            rows.collect::<rusqlite::Result<_>>().map_err(failed)
        }
    }
}

#[cfg(feature = "postgres")]
mod postgres {
    use postgres::types::{ToSql, Type};

    use super::{Cell, Param, Sql};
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
                }
            })
            .collect()
    }

    impl Sql for Store {
        fn write(&mut self, sql: &str, params: &[Param<'_>]) -> Result<u64, Refusal> {
            self.client().execute(sql, &bound(params)).map_err(failed)
        }

        fn read(&mut self, sql: &str, params: &[Param<'_>]) -> Result<Vec<Vec<Cell>>, Refusal> {
            let rows = self.client().query(sql, &bound(params)).map_err(failed)?;
            Ok(rows
                .iter()
                .map(|row| {
                    (0..row.len())
                        .map(|column| {
                            let kind = row.columns()[column].type_();
                            if *kind == Type::BOOL {
                                row.get::<_, Option<bool>>(column)
                                    .map_or(Cell::Null, |held| Cell::Int(i64::from(held)))
                            } else if *kind == Type::INT8 {
                                row.get::<_, Option<i64>>(column)
                                    .map_or(Cell::Null, Cell::Int)
                            } else {
                                row.get::<_, Option<String>>(column)
                                    .map_or(Cell::Null, Cell::Text)
                            }
                        })
                        .collect()
                })
                .collect())
        }
    }
}
