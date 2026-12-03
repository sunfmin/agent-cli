---
# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary`.
name: agent-cli
description: How every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Use whenever the user wants to build or design a new CLI or command-line tool, whatever it does and whether or not they mention agents or Rust, wants a new subcommand, or is deciding a CLI's output, errors, help or release. Load it together with any general design skill, since it fixes the language and structure those leave open.
---

# `agent-cli`

How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.

An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool. A new tool starts from `agent-cli new`: run `agent-cli new --help` first.

`agent-cli` answers its help in Markdown on stdout rather than as a JSON object: the one exception it makes to [the output contract](help:output). Every other command answers one JSON object. A failure is one JSON object, `{"error": "…"}`, and exit 1. Its skill is this whole manual, not a few lines sending the agent here, so an agent without the tool installed still has every rule.

## Usage

```
agent-cli [COMMAND]
```

## Commands

### Run by the agent

#### `agent-cli new`

Writes a new tool's skeleton: a cargo workspace whose `./gate.sh` is green as written.

Run it once per tool, before any of its code. It reads only whether `--dir` exists and what it holds, and writes the skeleton there: `crates/<name>-core`, a pure crate Flux checks, holding the `Request`, the `Answer`, an exit code bounded by its constructor and the refusal codes; `crates/<name>-service`, holding `handle`; `crates/<name>`, the binary, with one command, `doctor`, its help on agent-help pinned to the agent-cli commit this binary was built from, and a test of the real binary; `gate.sh`, `verify.sh`, and `agent-cli.toml`, recording `--with`, `--no-release` and the skeleton's version, 2. Run the tool's `./gate.sh` next, then add its commands by the pattern of `doctor`, and of each capability's pattern.

It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…"}]}`: every file it wrote, and what the new tool still lacks, each with its fix. It asks nothing: every choice is an argument. With `--dry-run` it writes nothing and answers the same.

It may refuse, naming every fault at once, writing nothing, and exiting 1 with `{"error": "…", "faults": [{"code": "…", "message": "…", "fix": "…"}]}`, each code one of:

- `bad_name`: The name is not one a tool can have: lowercase ASCII letters, digits and single `-` between them, starting with a letter, at most 40 characters, since it names the binary and its crates.
- `unknown_capability`: `--with` names a capability there is not: the capabilities are `db`, `serve`, `jobs` and `stream`.
- `not_empty`: The target directory exists and holds something: `new` writes only into a directory that is missing or empty, so it never overwrites anything.
- `not_a_directory`: The target is a file, not a directory.

`--with` writes each capability's code on agent-cli-runtime, pinned to the same commit, around a pattern to replace, each a finding naming the topic to follow: `db`, the migration steps of one table, `entry`, `db export` and a `doctor` that reads it; `serve`, `serve`, `help api` and the binary's features `local`, `serve` and `remote`, whose client build, `--no-default-features --features remote`, has no store, and a gate that runs the tests against a server from it and from the all-in-one build; `jobs`, `fill`, a job of two checkpointed steps, and `job`; `stream`, `count`, which reads stdin. A kill midway leaves `--dir` as it was: the files are written beside it, then moved there whole.

##### Usage

```
agent-cli new [OPTIONS] <NAME>
```

##### Arguments

- `<NAME>`: The tool's name: its binary's, and its crates' prefix, such as `plans`.
- `--dir <PATH>`: Where to write it, a directory that is missing or empty; `./<name>` when not given.
- `--with <CAPABILITY,…>`: The capabilities the tool chooses, comma-separated: `db`, `serve`, `jobs`, `stream`; `jobs` brings `db`.
- `--dry-run`: Writes nothing: answers what it would write.
- `--no-release`: The tool is not released: `agent-cli.toml` says `release = false`, and no release is a finding.

#### `agent-cli help`

Shows one topic of this manual, or all of it.

`agent-cli help release` shows how a tool is released; `agent-cli help all` shows every topic, in full. With no topic it answers what `agent-cli --help` does.

##### Usage

```
agent-cli help [TOPIC]
```

##### Arguments

- `[TOPIC]`: The topic, such as `release`, or `all`.

## Topics

### `agent-cli help beliefs`

Six beliefs, from which every other rule follows.

1. **Decide purely, act thinly.** A decision is a function of its arguments and can be proved. An action touches the world and can only be tested. Keep them apart and make the second one small.
2. **A rule is a type, not a habit.** What a checker can refuse, nobody has to remember.
3. **One home per fact.** Everything else is derived from it or tested against it.
4. **The process holds nothing.** Truth lives in the world (files, other CLIs, the tool's own database) and is read again each request, never cached in memory.
5. **Answer; never ask, never help yourself.** Install nothing, log nobody in, prompt for nothing. Refuse, and give the line that fixes it.
6. **The reader is literal.** It does not guess, read source, or see colour.

### `agent-cli help crates`

A tool is one cargo workspace in Rust: pure crates decide, one effect crate acts, a thin binary carries the command to it.

- **Pure crates**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. `publish = false`.
- **One effect crate**, a library holding `handle(Request) -> Answer` ([handle](help:handle)). It reads the world, asks the pure crates what to do, and does it.
- **One binary crate**: parse, `Request`, the transport, `Answer`, print, exit code; its cargo features choose the build ([serve](help:serve)). `main.rs` is one line calling `main(args) -> ExitCode`.

#### Pure and effect

- A crate is pure or it is not: no crate is mostly pure. When a change would put I/O in a pure crate, the effect crate reads it and passes what it read in as an argument.
- A bound is a type whose only constructor checks it (a key's length, a value's size, a version from 1); every later function takes the type, so nothing out of bounds gets past the edge.
- When a format is small (a file format, a number kind), own its reader in a pure crate rather than depend on a crate Flux cannot check, and record why in a decision. Refuse past a fixed width (`too_large`) rather than add a big-number dependency or wrap.
- A reader the effect crate feeds a chunk at a time lets it choose: whole below a threshold, streamed above, never `read_to_end` on stdin.
- The answer is written with `writeln!` on `stdout().lock()`, a broken pipe a quiet end: `println!` panics, exit 101, when the reader closes early.

#### Deep crates

- A pure crate earns its place by depth: much deciding behind few functions, where its interface is all a caller must know, refinements, call order and refusals included.
- Run the deletion test: were the crate gone, would every caller re-check what its refinements now carry? If not, it only passes through; fold it into its caller.
- When a crate's shape is in question, design it twice: sketch two unlike interfaces (the fewest functions; the effect crate's commonest call made one line) and keep the one whose refinements stay smallest while callers need nothing more.

#### Dependencies

Dependencies stay few: `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`, and, for a tool that chose a capability, `agent-cli-runtime` with that capability's feature ([capabilities](help:capabilities)), which brings `rusqlite`, `tiny_http` and `ureq`. No async runtime.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled. That module is a real seam, filled twice, by the command and by its stand-in on `PATH`, so it needs no trait: a trait or generic with one filler is indirection, not a seam.

### `agent-cli help flux`

Every function of every pure crate is checked by Flux refinement types.

A pure crate opts in with `[package.metadata.flux]`, and the gate requires every function of every such crate proved: `0 trusted; 0 ignored`. A tool that does not use Flux yet is moved onto it by a change of its own, never as a side effect of another.

#### What to refine

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- Know its edge. Flux proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value.
- The proof starts at what the effect crate reports, not at the world: refine what crosses into the pure crate, and let the effect crate refuse what does not fit.
- Let the type that knows a limit make what depends on it: an index refined by a row's width, made only by the header that has that width, needs no bounds check where it is used; a conversion that takes a value refined by its kind cannot be written across kinds.
- State a struct's rule as its invariant (an id below the next id, a version that moves up by exactly one) and let only one method change it.
- What Flux cannot say, say with `proptest`, its strategy started at the edges random input rarely reaches (a bound, a DST transition found from the zone's offsets), or a broken rule stays green.
- Write the refinement before the body that meets it, and run Flux to see it refuse the code as it stands: a refinement never seen to fail proves nothing new.

#### When a function does not verify

No exemptions. Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, never move a function out of a pure crate to escape the check, and never edit the gate or `verify.sh` to accept a non-zero count: an exempted function is unproved while the count says otherwise.

- Read the failing obligation: which refinement, at which call.
- Strengthen the precondition the caller can prove, split the function so each part states what it needs, or change the type so the bad case cannot be built.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic in loop and string code (a `-= 1` under `while x > 0` with a `?` in the body is refused): they pass with no refinement work and loosen nothing.
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write it plainly: a loop, `Map::insert`, a hand-written impl.
- A query past its timeout is split or re-stated, never given more time.

#### The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest the tap has: it brings its own `fixpoint` and `z3`, so pin and build none of them. Depend on the Flux crates at the revision `brew info sunfmin/tap/flux-toolchain` names.
- `verify.sh` reads the tap fresh and refuses a missing or older toolchain, naming the `brew` command that fixes it. A missing toolchain is never a reason to skip Flux.
- Flux's flags live in `verify.sh`, the same for a run by hand as for the gate ([gate](help:gate)).
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.

### `agent-cli help output`

Every command prints exactly one JSON object on stdout, or a stream command one per line, the last its answer: that is the output contract.

- A failure is `{"error": "…"}` and a non-zero exit. Warnings go to stderr.
- An expected outcome is an answer with exit 0, not an error.
- An error names every fault at once, each with the line that fixes it.
- A stream command prints one `{"event": …}` per line before its answer, and its exit code is derived from that last line ([streams](help:streams)).
- Any exception to these is named in the top-level help.

#### Refusals

- Every refusal is a variant of one enum in a pure crate, its table of refusal codes: its code is the variant's name, its help the variant's doc comment, and it carries what its fix needs.
- The answer names the fix as a key, not inside prose: `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}`. `doctor` answers `findings`, each `{"finding", "fix"}`.
- A refused command changes nothing.
- Collect every fault before answering; stop early only where past a fault nothing more can be known (a broken byte stream).
- A command whose job is to fail a hook (a `check`) may exit non-zero on its finding: give it its own exit code, distinct from refusals, keep the refusal's shape, and name it in the top-level help. Exit codes are constants, placed in help by a placeholder.
- The exit code, and for a served command the HTTP status, is derived from the refusal in the pure crate, never chosen where it is printed ([handle](help:handle)).

### `agent-cli help manual`

Help is the only manual, written with [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help); its crate docs say how.

A tool whose help is not on agent-help yet (a hand-written `about`, `long_about`, `after_help` or help string of its own) is moved onto it first, in a commit of its own, before the change that touches its help: agent-help from git, pinned to a commit, and every existing command's and refusal code's text moved where its fact lives.

#### Where it lives

- Help is Markdown, written as doc comments on the type that is each fact's one home: a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. It is assembled when the tool is built; nothing is copied by hand.
- The types list the facts: clap's command tree and a table's enum variants, never a link-time collection. A fact left out is a failure, never a silent gap: a variant without help does not compile, a command without text fails `check`.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree (a clashing flag, a duplicate name), which clap otherwise panics on only when a run reaches it.
- The answer is the Markdown as written: no rendering, no wrapping, no width. Write each paragraph on one line.

#### What it answers

- `--help` answers the index: the tool's own text, then each command's line under its group, then each topic's line. `<command> --help` answers that command whole, `help <topic>` that topic, `help all` the whole manual; `-h` answers what `--help` does. What belongs to no command (how to sign in, the errors' shape, a concept every command shares) is a topic.
- A command's line in the index is the first line of its text; a topic's, the first sentence of its Markdown, so a topic opens with one. The tool's own text sends the reader to `<command> --help` before a command's first run.
- The manual says: what it is, what it needs, what to run first, the commands grouped by who runs them, the rules to know first, and every departure from the output contract.
- A command's help says: when to run it, what it reads and writes, what it answers (every key, with an example object), what it may refuse, what trips you up. Who runs it is its group, declared where it is defined.
- A command's or topic's help is written as a page of its own: its sections are `##` headings, the title left to the manual, which nests them under wherever it places that help.

#### What it never does

- A number, an exit code or a code list is written once, in code, and placed in help by a placeholder. A message names a topic by its topic reference, never by its name written out.
- agent-help leaves a placeholder inside a `.constant()` value as written: substitute it yourself, and a test asserts no help text holds `{const:`.
- Help names nothing its reader cannot open: no ADR numbers, no repository paths, no internal documents. The reader has the binary and its help, nothing else.

#### Shipping it

- Every tool ships `skills/<tool>/SKILL.md`: a description of when to use it and a few lines that send the agent to `--help`, the index, nothing more.
- `agent_help::check` is the one test that keeps the manual whole: every command has text and a group, every placeholder and topic link names something, every topic opens with a sentence, none is named `all`.
- When a command changes, its help changes in the same commit.
- Test it as a stranger: from `--help` and the command's `--help` alone, could an agent that never saw the tool run it?

### `agent-cli help state`

The process holds nothing: the truth lives in the world (files, other CLIs, the tool's own database), and each request reads it again, never from memory.

- No daemon state, no cache that is the truth, no file only this tool understands. The one exception is the tool's own database, its schema declared in code and exported as JSON by a command ([database](help:database)).
- Every write is idempotent: run twice, same world.
- Kill it anywhere and the next run finishes the job from what it reads.

#### Writes

- A write is whole: to a temp file beside the target, flushed, renamed over it, so a kill leaves the old file or the new. A write to the tool's own database is one transaction instead.
- Writes that may run at once take an exclusive lock on a file of its own (the rename replaces the target's inode); a read needs none. Without a lock, the help says to run one at a time.
- Writing what is already there changes nothing, version included, and answers `"changed": false`.
- A write answers `changed` and takes `--dry-run`, which decides from its arguments alone, reading no credential or environment, so it runs and is tested without them. A tool that only reads needs no dry run.

### `agent-cli help handle`

A command is data: clap parses it into a `Request`, one function `handle` answers it with an `Answer`, and the CLI only carries them.

- `Request` and `Answer` are serde types in a pure crate. The `Answer` is the JSON the command prints ([output](help:output)); a refusal is an `Answer` too.
- Every command runs through one function, `handle(Request) -> Answer`, in an effect library crate: the crate that reads the world, asks the pure crates, and acts.
- The binary is: parse, `Request`, a transport, `Answer`, print, exit code. The transport is in-process (a call to `handle`) or HTTP to a server's `handle` ([serve](help:serve)); nothing else differs.
- The HTTP API's bodies are `Request` and `Answer` themselves: there is no second schema of the API to keep in step.
- The exit code and the HTTP status are both derived from the refusal, in the pure crate that holds the refusal codes, so a local run and a remote call answer the same: same JSON, same exit code.

#### Which machine it reads

- `handle` reads only the machine it runs on. Run locally, that is the caller's; served, the server's.
- A command that needs the caller's machine (its files, its CLIs, its environment) has the client read it and put what it read in the `Request`, as the effect crate passes what it read to a pure crate. `handle` then decides from the `Request`, wherever it runs.
- Each command's help says which side it reads: the caller's machine, through the `Request`, or the machine `handle` runs on.

### `agent-cli help capabilities`

Every tool has the core; a database, a server, jobs and streams are capabilities it chooses, and a tool that does not need one does not take it.

- **The core**, in every tool: the pure crates, `handle` ([handle](help:handle)), the help, the gate, the fits (slimfit, truefit, docfit), the release.
- **The capabilities**: `db` ([database](help:database)), `serve` ([serve](help:serve)), `jobs` ([jobs](help:jobs)), `stream` ([streams](help:streams)). `jobs` implies `db`.
- They are chosen at `agent-cli new --with <capability>,…` and one is added later with `agent-cli add <capability>`. The tool records its choice, and the version of the skeleton it was made from, in `agent-cli.toml` at its root.
- The rules of the database, the builds, HTTP and listening hold only for a tool with `db` or `serve`; a core tool has none of them.

#### The runtime

- What every tool would otherwise write again (opening and migrating the database, the HTTP transport and server, the job runner, the NDJSON stream) is one library, `agent-cli-runtime`, in the agent-cli repository, with the features `db`, `serve`, `jobs`, `stream`.
- A tool depends on it from git, pinned to a commit, as on agent-help, with only the features it chose. An upgrade of the runtime is a bump of that commit.
- Its `db`, `serve`, `jobs` and `stream` are built, and `job-command`, the `job` command and its answers alone, for a client build, which has no store: `agent_cli_runtime::db::Store` opens, migrates and exports the store; `serve::Server` serves `handle`, `serve::call` is the client, `serve::Api` lists the paths for `help api`; `jobs::Jobs` queues, waits for, cancels, resumes, runs and follows jobs, and `jobs::JobCommand` is the `job` command; `stream::Events` is a stream's event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it. The runtime's `jobs` feature brings `stream`, for `job follow`. What it decides is in `agent-cli-runtime-pure`, which Flux checks. Its refusals are one table, `agent_cli_runtime::Refusal`, which the tool's help registers beside its own. `cargo doc -p agent-cli-runtime` says how; its `tests/bin/notes.rs` is a tool wired to it.
- A tool's repository holds only its own code: its `Request` and `Answer`, its `handle`, its list of migrations, its commands. Never a copy of the runtime: code copied into each tool and edited there cannot be brought back to one home.

#### Not built yet

`agent-cli new` writes the core skeleton and each capability `--with` names, wired to the runtime around a pattern to replace, but not the fits, the README or the release: each is a finding of its answer. `agent-cli add`, `doctor`, `next` and `upgrade` are rules this manual states before agent-cli has them: `agent-cli --help` lists what it answers today. Until each exists, follow its rule by hand, as these topics say.

### `agent-cli help database`

A tool with `db` keeps its own data in one SQLite database that belongs to `handle`, not to a server, so a local run and a served one read and write the same way.

- SQLite through `rusqlite`, its `bundled` feature, at the one version the runtime pins; the journal in WAL mode.
- A write is one transaction: the database's data is never written by temp file and rename ([state](help:state)), and a kill leaves the transaction whole or not begun.
- The default path is in the XDG data directory, `$XDG_DATA_HOME/<name>/<name>.db` (`~/.local/share` when unset); `--db <path>` or the environment variable `<NAME>_DB` overrides it.
- `handle` reads it again on each request, holding nothing between them.

#### Migrations

- Opening the database migrates it, idempotently. Its version is SQLite's `user_version`; the steps are an ordered list in a pure crate, step `n` taking the store from version `n - 1` to `n`, each step and its `user_version` written in one transaction.
- A store at a version newer than the binary knows is refused: `store_newer`, its fix to upgrade the tool. It is never written by an older binary.
- Steps are only appended: a released step is never edited, since stores already past it will not run it again.

#### Export

The schema is declared in code, and a `db` command answers the whole store as JSON (`<name> db export`), so the database is never a file only this tool understands.

### `agent-cli help serve`

A tool with `serve` builds as one, two or three binaries of one name: local, server and client, chosen by cargo features of its one binary crate.

#### Builds

- `local`, the default: `handle` and the database in the process.
- `serve`: adds `<name> serve`; needs `local`, since it serves the `handle` in the process.
- `remote`: an HTTP client to a server's `handle`, chosen by `--server <url>` or the environment variable `<NAME>_SERVER`.
- The builds: all-in-one, `local,serve,remote`; a server, `serve`; a client, `--no-default-features --features remote`, which has no `rusqlite` and no `handle` crate in it.
- Each build's binary has the tool's one name. A release ships the all-in-one build ([release](help:release)).

#### HTTP

- HTTP/1.1 and JSON. Each command has one path, derived from clap's command tree: `POST /<command>/<subcommand>`. The request body is the `Request`, the response body the `Answer`, and the status is derived from the refusal as the exit code is ([handle](help:handle)).
- `tiny_http` serves and `ureq` calls: no async runtime, no `tokio`. A request is served by `std::thread`.
- `<name> help api`, made from the same help, lists every path with its command's line, so the API has no document of its own.

#### Listening

- `serve` listens on `127.0.0.1` by default, without auth.
- A listen address that is not loopback is refused until the tool's own decision record decides its auth: the refusal names that fix. No tool serves another machine without one.

### `agent-cli help jobs`

A tool with `jobs` runs a long command as a job: a row of its database, run by a process of its own, answered at once and followed later.

- Each command declares itself quick or a job, in its pure crate; its help says which.
- A job command answers at once `{"job": "<id>", "status": "queued"}` with exit 0. With `--wait` it waits and answers the job's final `Answer`; `--timeout <seconds>` bounds the wait, and a timeout answers the job's state, `"timed_out": true`, under an exit code of its own: the runtime's `TIMED_OUT`, 3.
- A job is a row of the tool's database, run by `<name> job run <id>` in its own process: spawned detached by the CLI, or by `serve`, with the same code.
- Its subcommands: `job list`, `show`, `wait`, `follow`, `cancel`, `resume`. Served, `wait` is a long poll; `run` is the binary's own, never sent to a server. `follow` is a stream ([streams](help:streams)): the job's events, kept in the database as its command emits them, then its answer.
- The job tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`.

#### Lost and resumed

- The runner beats a lease in the job's row, 10 seconds unless `<NAME>_JOB_LEASE_MS` says otherwise. A job past its lease is lost, and any command that reads it answers so: none has to be running to notice.
- A job is written in idempotent steps, each checkpointed in the database, so `job resume <id>` continues from the last one done.
- A step that cannot be repeated (a payment, a message sent) fails the job if it was lost there, with the fix: run it again.
- `serve` resumes its own lost jobs when it starts.

#### How many run

- At most N jobs run at once: by default half the cores, set by a flag or `<NAME>_JOBS` and kept in the database's config. The rest queue.
- Each runner, as it ends, takes the next queued job. There is no daemon: the queue is the database, and the runners are processes and `std::thread`, never an async runtime.

### `agent-cli help streams`

A tool with `stream` has commands whose output is a stream: one JSON event per line, the last line its answer.

- Each command declares itself a stream or not; its help says which.
- A stream command's stdout is NDJSON: one `{"event": …}` per line, then its `Answer` as the last line. The exit code is derived from that last line, as any command's is from its answer ([output](help:output)).
- Its `handle` also takes a reader and an event sink. Locally the reader is stdin and the sink is stdout. The reader is fed a chunk at a time, never `read_to_end`, so a stdin of any length streams through in bounded memory.
- An event that cannot be written, its reader gone (`| head -1`, a client that left), refuses `closed`: the command stops there and the process ends quietly, nothing on stderr.
- Remotely, the client sends a chunked request body, the `Request` as its first line and then stdin as it is read, and the server answers a chunked body, status 200, each line as it is emitted: both NDJSON, the answer byte for byte what the CLI prints locally. Both bodies flow at once, so the client is the runtime's own socket, not `ureq`, which sends a whole body before it reads.
- `<name> help api` marks each stream's path.
- `job follow` streams a job's events by reading them from the database ([jobs](help:jobs)): the runner keeps each event its command emits as a row.
- No SSE, no WebSocket. A browser client, once one exists, gets an SSE encoding derived from the same events.

### `agent-cli help alignment`

A tool is kept aligned with these rules by agent-cli itself: it reads a tool's repository and answers how it has drifted, each drift with its fix.

- `agent-cli doctor` reads any tool's repository and answers its drift from the current rules, each finding with its fix.
- A deliberate departure is declared in the tool's `agent-cli.toml`: the rule, and the decision record that decides it. A declared departure is no drift. One only written in a decision record's prose is drift: prose cannot be checked.
- `agent-cli next --all` answers the same drift as tasks, in the form factorium's idle runs file (as `slimfit`, `truefit` and `docfit next --all` do). agent-cli never files an issue itself.
- `agent-cli add <capability>` adds one capability ([capabilities](help:capabilities)).
- `agent-cli upgrade`, with `--dry-run` to only say what it would do, rewrites the skeleton's files, each headed "generated by agent-cli, do not edit": `verify.sh`, `packaging/`, the CI workflow, the runtime's pinned commit. What the tool's own files need, it only reports.

### `agent-cli help every-tool`

Every tool has a `doctor`, a command that changes nothing, and a stamped `--version`.

- `doctor`: reads everything, changes nothing, names the fix of each finding.
- A command that says what would happen and changes nothing.
- `--version` stamped by `build.rs`: `1.2.3` for a release, otherwise `1.2.3+<commits>.g<commit>[.dirty]`.

### `agent-cli help tests`

A tool is tested by running its real binary against stand-ins for the CLIs it runs.

Test on every change, and before anything else when something is reported broken: then the diagnosis loop comes first ([diagnose](help:diagnose)).

#### Where tests go

- A test crosses the seam a caller crosses: a pure crate's public functions, or the binary's arguments, stdout and exit code. One that reaches a private part, or breaks on a refactor that kept behaviour, tests past the interface: move it to the seam.
- Run the real binary, the one cargo built for the test at `env!("CARGO_BIN_EXE_<name>")`, with std's `Command`; assert its JSON and its exit code.
- An expected value comes from outside the code: a literal worked by hand, the spec's example, the other CLI's real output. A `proptest` states a property (a round trip, an order, a bound); one that recomputes the answer the code's way passes by construction.
- A refusal has a test asserting its fix; a write, one that runs it twice, one that kills it midway, and, where it locks, one of many processes at once.
- Where the tool can check something of its own repo (its README), the gate runs it there.

#### Stand-ins

- Stand in for each external CLI with a cargo example placed first on `PATH` (or a script, where the tool's siblings use one). Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.
- Run under `env_clear` with only its own directory on `PATH`, a script stand-in has no coreutils: it reads stdin with the shell's `read`, or the test adds `/bin`.
- That stand-in, a temp directory, and the clock and seed passed in are the only fakes; a crate of your own runs as it is.
- A stand-in is as awkward as the real system where the tool depends on it: unique ids, pages, an order its docs do not promise. What the tool relies on (an order, a filter) it does itself in a pure crate, and the stand-in serves out of order to prove it.
- A stand-in for a metered system (a budget of requests an hour or a day, reads, writes, money) carries a table of what each call costs, measured on the real system, in one place the tests and the docs both read, and sums what each run spends. Each command's test asserts what it spent beside the calls it made, and a test writes the repo's `docs/budget.md` (command, calls, each cost) and fails when the file differs, so the gate fails a change that spends more without the table saying so. A batch call the real system offers is used, and its row shows it.

#### Fixtures

- A fixture that is itself a cargo project carries its own empty `[workspace]` table and committed `Cargo.lock`, and runs from a copy under `std::env::temp_dir()`, its target dir there too: in the source tree it joins the enclosing workspace and leaves build output, and under `target/` a walker honouring `.gitignore` never sees it.
- A fixture git repo inside the source tree finds the enclosing repo and the user's config: its test sets `GIT_CEILING_DIRECTORIES` to the fixture's parent, `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`.

#### Red, green, refactor

- One behaviour per cycle, a tracer bullet: one failing test at one seam, the least code that passes it, then the next. Tests written all ahead test a shape you imagined.
- Red is seen, not assumed: run it and read it fail on its own assertion, not on a compile error or a missing stand-in. Where the test or check already exists, break the code or its input once (a constant, a format width, a scratch copy of a file it reads) and watch that one go red, naming what you broke. In a pure crate the red may be a refinement Flux refuses ([flux](help:flux)).
- Refactor only on green, with the tests as they are; the gate runs after.

### `agent-cli help diagnose`

When a tool is reported broken, build the loop before any theory: one command that goes red on the symptom.

- First one command, already run, that goes red on the symptom as reported (its JSON key, its exit code, a stand-in's recorded call), the same each run, in seconds, unattended: a failing test, the binary on a fixture input, a `proptest`, or `git bisect run` when it once worked. Reading source for a cause before that command exists is the failure the loop prevents.
- A failure that comes and goes: pin the clock and seed passed in, loop it, run it in parallel, until it goes red often enough to chase. With no loop after trying, say so, naming what you tried.
- Minimise: cut the input, the flags and the stand-in's state one at a time, rerunning the loop after each cut, until every part left is needed for red; for a property, `proptest`'s shrinking does it.
- Rank three to five causes, each with what it predicts, and test them in order, one change at a time. A probe writes to stderr under one tag, never to stdout, whose one JSON object it would break.
- The minimised repro becomes the regression test at the seam where the bug happens, red before the fix and green after; then the first loop runs again. Where no seam reaches it, that is the finding: the change says so, never a test faked nearby.
- Done when the first loop is green, the regression test is in, a search for the probe's tag finds nothing, and the change names the cause found.

### `agent-cli help gate`

One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, `cargo nextest run`. It pins its toolchain and trusts nobody's `PATH`.

- Flux runs alone, before the tests: beside them it shares the cores, and its time measures them.
- `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`, so a run by hand checks what the gate checks: a solver query past twenty seconds fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.

### `agent-cli help release`

A release is a pushed version tag: `packaging/release.sh` builds all five platforms on a Mac, and the tap's release workflow signs and publishes the macOS binary.

- A release ships the all-in-one build: every capability the tool chose, local, server and client in one binary ([serve](help:serve)).
- Pushing tag `v<version>` marks a release. The tag must equal `Cargo.toml`'s version.
- `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms on stable: the macOS universal binary (arm64 and x86_64) natively, Linux (arm64, x86_64; musl) with `cargo-zigbuild`, Windows (x86_64; msvc) with `cargo-xwin`. It refuses before building when a tool or target is missing, and names the line that installs it. It signs nothing and needs no secret.
- The macOS universal binary is signed, notarized and published only by `sunfmin/homebrew-tap`'s release workflow. The repo publishes the Linux and Windows archives unsigned beside it: Linux in the same Homebrew formula, Windows through `sunfmin/scoop-bucket`.
- A release's tests run on the Mac, in `release.sh`.
- Before packaging, check every binary's arch, and that `--version` says the release for each one the Mac can run.
- Install is one line per platform:
  - macOS, Linux: `brew install <owner>/tap/<name>`
  - Windows: `scoop bucket add <owner> https://github.com/<owner>/scoop-bucket`, then `scoop install <name>`
- The Homebrew formula and the Scoop manifest are both generated from the built archives (url, hash, version), never written by hand, and pushed to the tap and the bucket; the tap's release workflow fills in the macOS binary's url and hash once it has signed it.
- Each says the same three things in its own words: the CLIs the tool runs (`depends_on` / `depends`), what the installer cannot install (`caveats` / `notes`), and a check that `--version` is the release (`test do`; for Scoop, in `release.sh` before packaging).

### `agent-cli help words`

Terms go in `GLOSSARY.md` and decisions in `docs/adr/`: see the skill `domain-modeling`.

Module and interface comments: see the skill `comments-first`.

### `agent-cli help checklist`

Check each of these before a tool ships.

- [ ] No pure crate does I/O; Flux says `0 trusted; 0 ignored`
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] `agent_help::check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] Every command is a `Request` answered by `handle`; run locally and through `serve`, it answers the same JSON and exit code
- [ ] Each command's help says which machine it reads, and, with `jobs` or `stream`, whether it is a job or a stream
- [ ] `agent-cli doctor` finds no drift, or each departure is declared in `agent-cli.toml`
- [ ] `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms, and the tap's release workflow publishes them
- [ ] The installed `--version` equals the tag
