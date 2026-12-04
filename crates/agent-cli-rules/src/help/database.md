A tool with `db` keeps its own data in one SQLite database that belongs to `handle`, not to a server, so a local run and a served one read and write the same way.

- SQLite through `rusqlite`, its `bundled` feature, at the one version the runtime pins; the journal in WAL mode.
- A write is one transaction: the database's data is never written by temp file and rename ([state](help:state)), and a kill leaves the transaction whole or not begun.
- A write that reads first takes the write lock first: its transaction is immediate (`TransactionBehavior::Immediate`). A deferred one reads under a shared lock, and when another write commits before it writes, SQLite refuses it `database is locked` at once, whatever the busy timeout, since what it read is stale. Served, writes come at once from many requests; the skeleton's `add` takes the lock first, its dry run, which writes nothing, does not.
- The default path is in the XDG data directory, `$XDG_DATA_HOME/<name>/<name>.db` (`~/.local/share` when unset); `--db <path>` or the environment variable `<NAME>_DB` overrides it.
- `handle` reads it again on each request, holding nothing between them.
- A write's `--dry-run` ([state](help:state)) runs the write's own transaction, its reads and its decision, and neither writes nor commits: it answers as the write would, `not_found`, `changed` or the id a new row would get, from what the store holds. It opens the store as every command does, migrating it, and reads nothing else: no credential, no network, no environment but what finds the store. The skeleton's `add` is one, its test holding that the store has no row of it after.

## Migrations

- Opening the database migrates it, idempotently. Its version is SQLite's `user_version`; the steps are an ordered list in a pure crate, step `n` taking the store from version `n - 1` to `n`, each step and its `user_version` written in one transaction. Processes and threads that open it at once, a store not yet made included, each wait their turn, so it is made and migrated once and nothing opens it first to warm it.
- A store at a version newer than the binary knows is refused: `store_newer`, its fix to upgrade the tool. It is never written by an older binary.
- Steps are only appended: a released step is never edited, since stores already past it will not run it again.

## Export

The schema is declared in code, and a `db` command answers the whole store as JSON (`<name> db export`), so the database is never a file only this tool understands.
