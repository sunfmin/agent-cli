Every tool has the core; a database, a server, jobs, streams, sessions, operators and support are capabilities it chooses, and a tool that does not need one does not take it.

- **The core**, in every tool: the pure packages, `handle` ([handle](help:handle)), the help, the gate, the fits (slimfit, truefit, docfit), the release.
- **The capabilities**: `db` ([database](help:database)), `postgres`, the same store on Postgres for many servers sharing one database ([database](help:database)), `serve` ([serve](help:serve)), `jobs` ([jobs](help:jobs)), `stream` ([streams](help:streams)), `session` ([sessions](help:sessions)), `operators` ([operators](help:operators)), `support` ([support](help:support)). A tool has one store, `db` or `postgres`, never both: the generator's `new` and `add` refuse the second, `two_stores`. `jobs` needs a store, and brings `db` when the tool has neither; `session` and `operators` need a store and `serve`, and each brings `serve`, and `db` when the tool has neither store; `support` needs a store, `serve`, `session` and `operators`, and brings each.
- They are chosen at the generator's `new --with <capability>,…` and one is added later with its `add <capability>` ([alignment](help:alignment)). The tool records its choice, and the version of the skeleton it was made from, in its tool file, the generator's, at its root.
- The rules of the database, the builds, HTTP and listening hold only for a tool with a store or `serve`; a core tool has none of them.

## The runtime

- What every tool would otherwise write again (opening and migrating the database, the HTTP transport and server, the job runner, the NDJSON stream) is one library, the runtime, with a part for each capability, `db`, `serve`, `jobs`, `stream`, `session`, `operators`, `support`, and `postgres`, the store on Postgres in place of `db`'s SQLite.
- A tool takes it at one version, as it takes the help library, with only the parts it chose. An upgrade of the runtime is a move to a newer version.
- A client build, which has no store, takes of each part only the command and its answers. Each store keeps its changes ([database](help:database)), and `stream` comes with `jobs`, for `job follow`, and with each store, for `changes --follow`. The runtime also reads another command's answer, `input` ([compose](help:compose)), and starts the throwaway Postgres cluster of a test, `cluster`. What it decides is in a pure package of its own, which the prover checks. Its refusals are one table, which the tool's help registers beside its own.
- A tool's repository holds only its own code: its `Request` and `Answer`, its `handle`, its list of migrations, its commands. Never the runtime edited: code edited in each tool cannot be brought back to one home.

## Not built yet

The generator's `new` writes each capability `--with` names wired to the runtime around a pattern, not the tool's own code: each is a finding of its answer, naming the topic to follow as it replaces the pattern. Its README and its skill are seeds, written for the tool to fill in.
