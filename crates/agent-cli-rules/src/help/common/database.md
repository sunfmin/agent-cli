A tool with `db` keeps its own data in one SQLite database that belongs to `handle`, not to a server, so a local run and a served one read and write the same way.

A tool chooses one store when it is built: `db`, SQLite, for a tool whose data lives on the machine it runs on, a CLI's; `postgres`, below, for a tool that runs as many `serve` processes, on one machine or more, reading and writing the same data at once. Its migration steps are written in one SQL dialect, so a tool has one store, never both.

- SQLite built into the tool, at the one version the runtime pins; the journal in WAL mode.
- A write is one transaction: the database's data is never written by temp file and rename ([state](help:state)), and a kill leaves the transaction whole or not begun.
- A write that reads first takes the write lock first: its transaction is immediate. A deferred one reads under a shared lock, and when another write commits before it writes, SQLite refuses it `database is locked` at once, whatever the busy timeout, since what it read is stale. Served, writes come at once from many requests; the skeleton's `add` takes the lock first, its dry run, which writes nothing, does not.
- The default path is in the XDG data directory, `$XDG_DATA_HOME/<name>/<name>.db` (`~/.local/share` when unset); `--db <path>` or the environment variable `<NAME>_DB` overrides it.
- `handle` reads it again on each request, holding nothing between them.
- A write's `--dry-run` ([state](help:state)) runs the write's own transaction, its reads and its decision, and neither writes nor commits: it answers as the write would, `not_found`, `changed` or the id a new row would get, from what the store holds. It opens the store as every command does, migrating it, and reads nothing else: no credential, no network, no environment but what finds the store. The skeleton's `add` is one, its test holding that the store has no row of it after.

## Migrations

- Opening the database migrates it, idempotently. Its version is SQLite's `user_version`; the steps are an ordered list in a pure package, step `n` taking the store from version `n - 1` to `n`, each step and its `user_version` written in one transaction. Processes and threads that open it at once, a store not yet made included, each wait their turn, so it is made and migrated once and nothing opens it first to warm it.
- A store at a version newer than the binary knows is refused: `store_newer`, its fix to upgrade the tool. It is never written by an older binary.
- Steps are only appended: a released step is never edited, since stores already past it will not run it again.

## Changes

A store keeps what its writes changed, and anyone reads it from a cursor on: a caller that must notice a change, an agent waiting for one or a GUI showing it at once, follows the changes instead of reading the whole store again and again.

- A write that changed something (`"changed": true`) appends, in its own transaction, one row per thing it changed to the runtime's table `changes`: `{cursor, at, kind, id, from, to}`, `kind` the tool's name for the thing (`entry`), `id` its id as text, `from` and `to` its JSON before and after, `null` for one created or deleted, its personal fields masked as answers mask them ([operators](help:operators)). A write that changed nothing (`"changed": false`) and a `--dry-run` append nothing, and a reader never sees a change whose write did not commit. A write that commits without appending is drift `agent-cli doctor` names, `changes` ([alignment](help:alignment)).
- The cursor is opaque: a string the tool hands out and takes back, which a caller never compares or parses. On the table `changes` it is the row's `seq`, which only grows, as text.
- A read answers the store's cursor beside its data, read in the same transaction (on Postgres the read's transaction is `REPEATABLE READ`, one snapshot for both): the skeleton's `get` and `db export` do. A caller reads once whole, then `changes --since` that cursor, missing no change and seeing none twice.
- `<name> changes [--since <cursor>] [--kind <kind>] [--limit N]` answers `{"changes": […], "cursor"}`: the changes after the cursor, oldest first, at most 100 unless `--limit` says, and the cursor to pass next; with no `--since`, every change kept. With `--follow` it is a stream ([streams](help:streams)): one event per change as its write commits, read every 20 ms as `job follow` reads, no daemon; its reader ends it, `closed` at the next change it cannot print. Served, `/changes` is a stream path of `help api`. Every tool with a store has it, answered by the runtime, whose stores bring `stream` for it: one that mounts none is drift `agent-cli doctor` names, `changes`, its fix to mount it, then append in each write, as one task ([alignment](help:alignment)).
- Changes are kept 7 days, unless the store's config says otherwise (`changes.retention_days` of `runtime_config`). A write prunes those older as it appends; no daemon does. A `--since` older than what is kept is refused `cursor_expired`, its fix to read the store whole again and take that read's cursor.
- On Postgres, sequence values commit out of order: a reader past seq N+1 would skip an N that commits after it read. So an append first takes the table's lock, `LOCK TABLE changes IN EXCLUSIVE MODE`, held to its commit, and changes commit in the order of their seqs; readers do not wait for it. On SQLite the one writer orders them.
- A tool whose store is an append-only log keeps no table `changes`: its log is its changes, each event one change, `{cursor, at, kind, id, event, data}`, the event's type and data in place of `from` and `to`, its cursor the log's position. A log never pruned never answers `cursor_expired`. Every change has `cursor`, `at`, `kind` and `id`.
- A tool whose store is its own, not the runtime's (an event log on a driver), is not asked for `changes`: its log is its history. One that mounts a `changes` command of its own all the same, taking `--since`, `--kind`, `--limit` and `--follow` and answering as above, keeps it whole: each of its writes records its change in the transaction it commits; on a log, writing the event is that record. A write that records its change some other way the doctor cannot read is a departure from `changes`, its decision record saying how ([alignment](help:alignment)).
- Only the store's changes are recorded: files and other CLIs are the world, not the tool's ([state](help:state)). The runtime's own tables, of jobs, sessions, operators and support, append none: a job has `job follow`, and an operator's write its row of the audit.

## The runtime's tables

A store holds the runtime's tables beside the tool's: `runtime_config`, `changes`, and with `jobs`, `session`, `operators` or `support` that feature's tables; on Postgres `store_version` too. The store answers which tables are the tool's own, which the runtime's, and which a wipe empties, derived from the runtime's migration steps, so a tool never names a table of the runtime's by hand nor lists the schema itself.

A tool's "delete all the user's data" (a wipe) does, with each:

- Its own tables, as the store answers them: deletes their rows.
- `changes`: deletes its rows, since its `from` and `to` hold the user's data. Its cursor still only grows, so a follower's cursor stays valid.
- `runtime_config`, and Postgres's `store_version`: never touches them. They hold the store's versions, not the user's data; a store with them deleted would migrate its tables again over the ones it holds. The runtime refuses a delete of their rows, or a truncate on Postgres: `runtime_config is the runtime's: a tool never deletes its rows`, failing the whole wipe's transaction.
- The tables of jobs, sessions, operators and support: leaves them to their own commands ([jobs](help:jobs), [sessions](help:sessions), [operators](help:operators), [support](help:support)).

## Export

The schema is declared in code, and a `db` command answers the whole store as JSON (`<name> db export`), so the database is never a file only this tool understands.

## Postgres

The runtime's `postgres` is the same store on Postgres, each rule above held the Postgres way. Its client is synchronous, as the rest of the runtime is: a tool has no async runtime of its own.

- `--db <URL>`, the shared flag for a URL in place of the one for a path, or `<NAME>_DB` is its connection string (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`). It has no default: with neither, `no_store_url`.
- Opening it migrates it with the tool's same ordered steps. Its version is the one row of the table `store_version`; each step and its version are one transaction that first takes a transaction-scoped advisory lock (`pg_advisory_xact_lock`) and reads the version again, so servers that open it at once wait their turn and it is migrated once. A store newer than the binary is refused, `store_newer`.
- A write is one transaction: a kill or a lost connection rolls it back, so it is whole or not begun.
- A write that reads first locks what it decides from before it reads, under Postgres's default isolation, read committed: `SELECT … FOR UPDATE` for rows that exist, `LOCK TABLE <table> IN SHARE ROW EXCLUSIVE MODE` when it decides from rows that may not (the next number, a name not yet taken). Without it, two servers decide from the same read and both write.
- A write's `--dry-run` runs the write's own transaction and rolls it back.
- With `jobs`, the job tables are migrated after the tool's steps, their version kept in `runtime_config` as SQLite's are, and the runtime's jobs run there.
- `<name> db export` answers the same JSON as SQLite's, the tables of its schema but `store_version`: an integer or a float a number, a boolean a boolean, `bytea` lowercase hex, any other type its text.
- Its tests run on a throwaway cluster of their own: a temp dir holding a copy (a clone where the filesystem has them) of a data directory `initdb` made once per host and Postgres version in the user's cache, `pg_ctl` starting it on a unix socket there, stopped and removed when the test ends. No container, no account, no server shared between tests. `tests/postgres.sh`, agent-cli's own, which `agent-cli new --with postgres` writes, and `upgrade` writes for a tool whose manifest takes the runtime's `cluster` without `postgres` (its tests run on a database of another's), names the Postgres they run, refusing a host without it with the line that installs it, and starts and stops a cluster, first removing this user's System V shared-memory segments a killed postmaster left (none attached, its creator dead), so killed runs never use up the host's; the runtime's `cluster` is one, for a test. The skeleton's tests start one each, and its gate one more for its server.
- How many of those tests run at once is capped by a test group of the test runner's, in a file `new`, `add postgres` and `upgrade` write and `doctor` finds missing: each cluster takes one System V shared-memory segment, a macOS host has 32 in all (`kern.sysv.shmmni`), and the test runner otherwise runs as many tests as the host has cores, so two runs side by side fail with `could not create shared memory segment: No space left on device`. A test of the tool's own that starts a cluster belongs under the group's filter; the file says the cap and how it was measured.
