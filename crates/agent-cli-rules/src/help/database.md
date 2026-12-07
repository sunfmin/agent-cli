## In Rust

- SQLite is `rusqlite`, its `bundled` feature. An immediate transaction is `TransactionBehavior::Immediate`.
- A write appends its changes with `changes::Edit::of::<T>(kind, id, from, to)`, masked by the marks of `T`, then `transaction.append(&[edit])` (`changes::Log`, on either driver's transaction). A read takes the cursor with `Log::cursor`, the retention is `Log::retain`, and `changes::Changes` answers `changes`; the runtime's `db` and `postgres` features bring `stream` for `--follow`.
- The tool's own tables are `Store::tables()`, the runtime's `Store::runtime_tables()`, and those a wipe empties, the tool's own and `changes`, `Store::wiped_tables()`, on either driver: a wipe deletes the rows of the last. A wipe appends no change: it empties `changes` too, and an append would write the user's data back into it; `doctor` reads a function that takes `wiped_tables()` and deletes rows as a wipe, no write lacking an append.
- On Postgres, the store is `pg::Store`, its client the synchronous `postgres` crate. Its `--db <URL>` is the shared flag `agent_help::DbUrl` in place of `agent_help::Db`. A write's transaction is `store.client().transaction()`. Its jobs run with `jobs::Jobs::postgres`, and a test's cluster is `cluster::Cluster`.
- The test group is nextest's, in `.config/nextest.toml`.
