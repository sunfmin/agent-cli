A tool with `jobs` runs a long command as a job: a row of its database, run by a process of its own, answered at once and followed later.

- Each command declares itself quick or a job, in its pure crate; its help says which.
- A job command answers at once `{"job": "<id>", "status": "queued"}` with exit 0. With `--wait` it waits and answers the job's final `Answer`; `--timeout <seconds>` bounds the wait, and a timeout answers the job's state, `"timed_out": true`, under an exit code of its own: the runtime's `TIMED_OUT`, 3.
- A job is a row of the tool's database, run by `<name> job run <id>` in its own process: spawned detached by the CLI, or by `serve`, with the same code.
- Its subcommands: `job list`, `show`, `wait`, `follow`, `cancel`, `resume`. Served, `wait` is a long poll; `run` is the binary's own, never sent to a server. `follow` is a stream ([streams](help:streams)): the job's events, kept in the database as its command emits them, then its answer.
- The job tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`.

## Lost and resumed

- The runner beats a lease in the job's row, 10 seconds unless `<NAME>_JOB_LEASE_MS` says otherwise. A job past its lease is lost, and any command that reads it answers so: none has to be running to notice.
- A job is written in idempotent steps, each checkpointed in the database, so the runner that takes a lost job on continues from the last one done.
- A runner takes the job it was spawned for, else the oldest job queued or lost, so the next runner to take a job also takes a killed runner's: on any process, or any server sharing a Postgres store. `job resume <id>` queues a lost job again and spawns its runner at once.
- A step that cannot be repeated (a payment, a message sent) fails the job if it was lost there, with the fix: run it again.
- `serve` resumes its own lost jobs when it starts.

## How many run

- At most N jobs run at once: by default half the cores, set by a flag or `<NAME>_JOBS` and kept in the database's config. The rest queue.
- Each runner, as it ends, takes the next queued job. There is no daemon: the queue is the database, and the runners are processes and `std::thread`, never an async runtime.
- On Postgres (`Jobs::postgres`, [database](help:database)) the queue and the cap are every server's: a runner takes a job in a transaction that holds the job table, so each job is taken by one runner and the cap counts them all.
