# The runtime has a Postgres store beside SQLite, and a tool chooses one

The owner, on 2026-12-04: "Agent CLI runtime 支持 PostgreSQL。" A production backend is to be written the agent-cli way, one Rust binary that is both its API and its operators' CLI, and to scale out: many `serve` processes reading and writing the same data at once. The runtime's store was one SQLite file that belongs to `handle`, which only processes on one machine can share.

So `agent-cli-runtime` has a feature `postgres`, `pg::Store`, the store on Postgres with each rule of `db` held the Postgres way (`help database`): found at `--db <url>` or `<NAME>_DB`, migrated on open by the tool's ordered steps, each step a transaction that takes `pg_advisory_xact_lock` first so servers opening it at once migrate it once, its version the one row of `store_version`, a newer store refused `store_newer`, a write one transaction, and `db export` the same JSON. A tool chooses `db` or `postgres` when it is built.

Its client is the synchronous `postgres` crate, which runs its own tokio inside it; the runtime's API stays synchronous.

Its tests start a throwaway Postgres cluster of their own, `initdb` into a temp dir and `pg_ctl` on a unix socket there, at the major version `tests/postgres.sh` names, which the gate runs first.

## Considered Options

- **Replace SQLite with Postgres**: a local CLI's data belongs in one file on its machine, with no server to run.
- **Choose at run time, by whether `--db` is a path or a URL**: a tool's migration steps would be written in two SQL dialects, and each tested twice.
- **An async client (`tokio-postgres`, `sqlx`)**: the runtime has no async runtime; `serve` and `jobs` would change throughout. Changing the client later changes only `pg`'s inside.
- **Tests against a container or a shared server**: a host would need docker or an account; a cluster per test needs only the Postgres binaries and takes under a second.

## Consequences

`jobs` still runs on SQLite only, and `agent-cli new` writes no tool with `postgres`: each is a change of its own after this one. The runtime's refusals have `no_store_url`, and `store`'s fix names a URL beside a path.
