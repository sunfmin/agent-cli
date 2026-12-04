Every tool has the core; a database, a server, jobs and streams are capabilities it chooses, and a tool that does not need one does not take it.

- **The core**, in every tool: the pure crates, `handle` ([handle](help:handle)), the help, the gate, the fits (slimfit, truefit, docfit), the release.
- **The capabilities**: `db` ([database](help:database)), `serve` ([serve](help:serve)), `jobs` ([jobs](help:jobs)), `stream` ([streams](help:streams)). `jobs` implies `db`.
- They are chosen at `agent-cli new --with <capability>,…` and one is added later with `agent-cli add <capability>`. The tool records its choice, and the version of the skeleton it was made from, in `agent-cli.toml` at its root.
- The rules of the database, the builds, HTTP and listening hold only for a tool with `db` or `serve`; a core tool has none of them.

## The runtime

- What every tool would otherwise write again (opening and migrating the database, the HTTP transport and server, the job runner, the NDJSON stream) is one library, `agent-cli-runtime`, in the agent-cli repository, with the features `db`, `serve`, `jobs`, `stream`, and `postgres`, the store on Postgres in place of `db`'s SQLite.
- A tool depends on it from git, pinned to a commit, as on agent-help, with only the features it chose. An upgrade of the runtime is a bump of that commit.
- Its `db`, `serve`, `jobs` and `stream` are built, and `job-command`, the `job` command and its answers alone, for a client build, which has no store: `agent_cli_runtime::db::Store` opens, migrates and exports the store; `serve::Server` serves `handle`, `serve::call` is the client, `serve::Api` lists the paths for `help api` and derives `help openapi`; `jobs::Jobs` queues, waits for, cancels, resumes, runs and follows jobs, and `jobs::JobCommand` is the `job` command; `stream::Events` is a stream's event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it. The runtime's `jobs` feature brings `stream`, for `job follow`. Its `postgres` feature is `pg::Store`, which opens, migrates and exports the store on Postgres, for a tool many servers run against one database; `agent-cli new` does not write it, a tool takes it in place of `db` in its Cargo.toml ([database](help:database)). Its `input` feature is `input::read`, the one reader of another command's answer ([compose](help:compose)), which the skeleton takes with `db`. What it decides is in `agent-cli-runtime-pure`, which Flux checks. Its refusals are one table, `agent_cli_runtime::Refusal`, which the tool's help registers beside its own. `cargo doc -p agent-cli-runtime` says how; its `tests/bin/notes.rs` is a tool wired to it.
- A tool's repository holds only its own code: its `Request` and `Answer`, its `handle`, its list of migrations, its commands. Never a copy of the runtime: code copied into each tool and edited there cannot be brought back to one home.

## Not built yet

`agent-cli new` writes each capability `--with` names wired to the runtime around a pattern, not the tool's own code: each is a finding of its answer, naming the topic to follow as it replaces the pattern. Its README and its skill are seeds, written for the tool to fill in.
