## In Rust

- SQLite is `rusqlite`, its `bundled` feature. An immediate transaction is `TransactionBehavior::Immediate`.
- A write appends its changes with `changes::Edit::of::<T>(kind, id, from, to)`, masked by the marks of `T`, then `transaction.append(&[edit])` (`changes::Log`, on either driver's transaction). A read takes the cursor with `Log::cursor`, the retention is `Log::retain`, and `changes::Changes` answers `changes`; the runtime's `db` and `postgres` features bring `stream` for `--follow`.
- A store of the tool's own mounts its `changes` as a variant `Changes` of its clap command enum (`#[derive(Subcommand)]`), `Changes { since, kind, limit, follow }`: `agent-cli doctor` reads that variant as mounted, as it reads `ChangesCommand` or `Changes::answer`, and the tool as having a store, so it reads each write: a function that commits a transaction (`.commit()?`) calls `.append(` in it, itself or through a function of its crate, as a log's append of its event does.
- The tool's own tables are `Store::tables()`, the runtime's `Store::runtime_tables()`, and those a wipe empties, the tool's own and `changes`, `Store::wiped_tables()`, on either driver: a wipe deletes the rows of the last.
- On Postgres, the store is `pg::Store`, its client the synchronous `postgres` crate. Its `--db <URL>` is the shared flag `agent_help::DbUrl` in place of `agent_help::Db`. A write's transaction is `store.client().transaction()`. Its jobs run with `jobs::Jobs::postgres`, and a test's cluster is `cluster::Cluster`.
- The test group is nextest's, in `.config/nextest.toml`.
