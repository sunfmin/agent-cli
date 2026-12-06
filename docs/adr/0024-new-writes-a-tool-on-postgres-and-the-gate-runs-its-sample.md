# `new` writes a tool on Postgres, and the gate runs its sample

The owner, on 2026-12-04, wanted agent-cli-runtime on PostgreSQL (ADR 0021), its jobs too (ADR 0022), and a tool to choose it as it chooses any capability (ADR 0013): `agent-cli new <name> --with postgres[,serve,jobs,stream]`, `db` and `postgres` refused together, the sample's `entry`, `db export` and `doctor` answering on Postgres as on SQLite, and this repo's gate running the Postgres sample on the same throwaway clusters as the runtime's tests.

So `postgres` is a capability of the skeleton beside `db`, and a store is one of them: `new` and `add` refuse both, `two_stores`, and `jobs` brings `db` only when the tool has neither. Where the two stores differ (the service crate's SQL, its client and lock, the migration step, `--db`'s help, the gate's server) a template holds a section for each; where they do not, one section names both.

A tool's `--db` on Postgres is a connection string, so its help is agent-help's shared flag `DbUrl` in place of `Db`'s file: `check` takes a flag as shared when it is whole one of the types its long name has.

`tests/postgres.sh` is the one home of the throwaway cluster: the Postgres it runs, the line that installs it, and how a cluster is started and stopped. The runtime's tests, a tool's tests (through the runtime's `cluster::Cluster`) and a tool's gate (for its server) all run it; `new --with postgres` writes it into the tool, as it writes `verify.sh`, and `upgrade` keeps it current. A file kept only by a choice is so a file of the skeleton `add` writes whole.

A tool can take the runtime's `cluster` without choosing `postgres`, its tests running against a database of another's: hoist did, with a hand copy of the script that missed a fix to it after its pin moved, and `doctor` said nothing.

So the script is kept, too, for a tool any of whose manifests takes agent-cli-runtime's `cluster`: `upgrade` writes it headed, and `doctor` finds it missing, stale, or unheaded. Unheaded it is still the skeleton's, a copy of agent-cli's, since no choice of the tool's gave it to edit.

The other way, `cluster::Cluster` carrying the script itself, was not taken: the gate of a tool with `postgres` runs the script for its server, so the file stays, and the tool would then have two copies.

## Considered Options

- **A section `db` that `postgres` keeps too, with sections for SQLite only**: fewer marker lines, but a section's names would no longer say which choice keeps it.
- **One cluster per gate run, its URL in `<NAME>_DB` for every test**: `slimfit init`, which `new` runs, runs the tests with no gate around them; and the rule of the database is a cluster per test.
- **The cluster's commands in Rust, in the runtime alone**: the gate's server needs one too, and a gate is shell.

## Consequences

The skeleton's version is 10. A tool's CI installs Postgres with pixi, by the line `tests/postgres.sh` names; it runs only on GitHub, so this repo's gate does not run it.
