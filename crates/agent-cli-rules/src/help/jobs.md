A tool with `jobs` runs a long command as a job: a row of its database, run by a process of its own, answered at once and followed later.

- Each command declares itself quick or a job, in its pure crate; its help says which.
- A job command answers at once `{"job": "<id>", "status": "queued"}` with exit 0. With `--wait` it waits and answers the job's final `Answer`; `--timeout <seconds>` bounds the wait, and a timeout answers the job's state under an exit code of its own.
- A job is a row of the tool's database, run by `<name> job run <id>` in its own process: spawned detached by the CLI, or by `serve`, with the same code.
- Its subcommands: `job list`, `show`, `wait`, `follow`, `cancel`, `resume`.

## Lost and resumed

- The runner beats a lease in the job's row. A job past its lease is lost, and any command that reads it answers so: none has to be running to notice.
- A job is written in idempotent steps, each checkpointed in the database, so `job resume <id>` continues from the last one done.
- A step that cannot be repeated (a payment, a message sent) fails the job if it was lost there, with the fix: run it again.
- `serve` resumes its own lost jobs when it starts.

## How many run

- At most N jobs run at once: by default half the cores, set by a flag or environment variable and kept in the database's config. The rest queue.
- Each runner, as it ends, takes the next queued job. There is no daemon: the queue is the database, and the runners are processes and `std::thread`, never an async runtime.
