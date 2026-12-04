# Jobs run in either store, and a runner takes a lost job on

The owner, on 2026-12-04, wanted agent-cli-runtime on PostgreSQL for a backend that scales out (ADR 0021), its jobs included: on Postgres they behave as on SQLite, each job is taken by one of the servers sharing the store, and a job whose server was killed is run on by another.

So `jobs` no longer brings `db`: a tool takes it beside `db` or `postgres`, and `Jobs::new` runs its jobs in the SQLite store, `Jobs::postgres` in the Postgres one. What a job command decides is written once; each store's SQL is a `Queue` of its own. On Postgres the job tables are the runtime's steps of its own, migrated after the tool's, their version in `runtime_config` as on SQLite.

A runner takes the job it was spawned for, else the oldest job that is queued or lost, as `job_to_take` in agent-cli-runtime-pure decides; a lost job does not count against the cap. A killed runner's job is so taken on by the next runner to take one, on any server, from its last checkpoint, with no `job resume`. Its attempt counter fences the killed runner out, as before.

A transaction that decides which job to take, or changes a job from what it read, takes the job table in `SHARE ROW EXCLUSIVE` mode first: the rule `help database` gives for a write that decides from rows, and the same one writer at a time as SQLite's immediate transaction. The cap then counts every server's runners.

## Considered options

- **`SELECT … FOR UPDATE SKIP LOCKED`**: takes one job per runner without waiting, but the cap is a count of running jobs, which two runners would read at once and both pass. A claim is a few milliseconds; runners wait their turn.
- **A lost job only resumed by `job resume` or a `serve` that starts**: a server killed with its jobs would leave them lost while every other server runs.
- **A daemon per server that sweeps lost jobs**: a process to run and watch; the runners already pass through the queue.

## Consequences

A job is lost only until another runner takes a job; with none submitted, `job resume` or a `serve` that starts runs it. Each read or write of a job opens its store, as the SQLite runner does: on Postgres a connection each, the price of holding nothing between requests.
