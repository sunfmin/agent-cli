## In Rust

The generator is agent-cli: its `new`, `add`, `upgrade`, `doctor` and `next` are `agent-cli new`, `agent-cli add` and so on, and the tool file is `agent-cli.toml`. The runtime is `agent-cli-runtime`, in the agent-cli repository, a tool's dependency from git pinned to a commit, as agent-help is, never a copy: an upgrade of it is a bump of that commit. Its parts are cargo features of the same names.

- Its `db`, `serve`, `jobs` and `stream` are built, and `job-command`, the `job` command and its answers alone, for a client build, which has no store: `agent_cli_runtime::db::Store` opens, migrates and exports the store; `serve::Server` serves `handle`, `serve::call` is the client, `serve::Api` lists the paths for `help api` and derives `help openapi`; `jobs::Jobs` queues, waits for, cancels, resumes, runs and follows jobs, and `jobs::JobCommand` is the `job` command; `stream::Events` is a stream's event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it. The runtime's `jobs` feature brings `stream`, for `job follow`, and its `db` and `postgres` bring it for `changes --follow`.
- Each store keeps its changes: `changes::Log` appends a write's changes in its transaction and reads the store's cursor, `changes::Changes` answers the `changes` command, and `changes-command` builds `changes::ChangesCommand` and its answers alone, for a client build.
- Its `postgres` feature is `pg::Store`, which opens, migrates and exports the store on Postgres, for a tool many servers run against one database ([database](help:database)), and its `cluster` feature, `cluster::Cluster`, the throwaway cluster a tool with `postgres`, or one testing against Postgres without it, starts for each of its tests, by the `tests/postgres.sh` agent-cli keeps in it.
- Its `session` feature is `session::Sessions`, which issues, refreshes and revokes a user's sessions in the store, `session::SessionCommand`, the `session` command, and `session::Bearer`, the authenticator that verifies an access token ([sessions](help:sessions)); `session-command` builds the command and its answers alone, for a client build.
- Its `operators` feature is `operator::Operators`, which issues and revokes operators' credentials, checks each command against the role it declares, plans an irreversible one before it runs, masks the personal fields of every answer and appends every write and every reveal to the audit, `operator::Guard`, the authenticator that verifies a credential, and `operator::OperatorCommand`, the `operator` command ([operators](help:operators)); `operator-command` builds the command, its answers and the client's `operator::headers` alone, for a client build.
- Its `support` feature is `support::Support`, which keeps users' feedback as tickets and their inbox, answers the `support` command, and calls the tool's `support::Push` inside a reply's transaction ([support](help:support)); `support-command` builds `support::SupportCommand` and its answers alone, for a client build.
- Its `input` feature is `input::read`, the one reader of another command's answer ([compose](help:compose)), which the skeleton takes with `db`.
- What it decides is in `agent-cli-runtime-pure`, which Flux checks. Its refusals are one table, `agent_cli_runtime::Refusal`.

### The libraries' API

Each topic's Rust part names the types and calls its capability takes. The rest, each signature and what it refuses, is in the doc comments of the libraries' sources, which cargo holds at the commit the tool pins; a checkout of agent-cli may be at another. In the tool's repository, this prints where they are:

```sh
cargo metadata --format-version 1 | jq -r '.packages[] | select(.name | test("^agent-(help|cli-runtime)")) | .manifest_path'
```

Beside each `Cargo.toml`, `src/lib.rs` opens with the crate's parts, one module each. agent-cli-runtime's `Cargo.toml` says what each feature brings, and its `tests/bin/notes.rs` is a tool wired to it; agent-help's `examples/plans.rs` is one wired to agent-help.
