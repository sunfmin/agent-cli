# agent-cli

A Claude Code skill: how to design and build command-line tools in Rust whose first reader is an AI agent.

```
npx skills add sunfmin/agent-cli -g
```

The binary, for macOS and Linux, and for Windows:

```
brew install sunfmin/tap/agent-cli
scoop bucket add sunfmin https://github.com/sunfmin/scoop-bucket
scoop install agent-cli
```

factorium cuts each release (`factorium.toml`'s `[cut]`) with
`packaging/release.sh`, as `agent-cli help release` says; `packaging/release.sh
doctor` names what a Mac lacks to build all five platforms.

The rules are the help of the binary `agent-cli` (`crates/agent-cli`): `agent-cli --help` lists them, `agent-cli help all` prints them whole, each topic's Markdown in `crates/agent-cli-rules/src/help/`: the rules that hold in any language in `common/`, which a generator for another language reads at a pinned commit, and their Rust form beside it. The skill, [`skills/agent-cli/SKILL.md`](skills/agent-cli/SKILL.md), is generated from it; after changing the help, rewrite it:

```
AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary
```

`agent-cli new <name>` sets a new tool up whole (`agent-cli new --help`): its skeleton, from the templates in `crates/agent-cli-skeleton/templates/`, its gate with the three fits, `factorium.toml`, CI, `packaging/release.sh` and its role, then runs rolesmith and the fits' inits there, or with `--in-repo` writes it into a subdirectory of an existing repository and answers what its root needs; `agent-cli upgrade` and `add` bring a tool's skeleton to the current one, and `agent-cli doctor` and `next --all` answer any tool's drift from the rules (`agent-cli help alignment`).

## agent-help

`crates/agent-help` is the library the skill writes help with: Markdown doc
comments on the types each fact belongs to (clap's commands, an enum of
refusal codes, a topic), assembled into one manual that answers `--help`
with its index (each command's and topic's one line), `<command> --help` with
that command, `help <topic>` with that topic and `help all` with the whole
manual, and `agent_help::check`, the one test that keeps it whole. `cargo doc -p agent-help --open` says how;
`crates/agent-help/examples/plans.rs` is a tool wired to it.

It has no release yet: a tool depends on it from git, pinned to a commit,
beside clap with its derive:

```toml
[dependencies]
agent-help = { git = "https://github.com/sunfmin/agent-cli", rev = "<commit>" }
clap = { version = "4.5", features = ["derive"] }
```

## agent-cli-runtime

`crates/agent-cli-runtime` is what a tool with `db`, `serve`, `jobs`,
`stream`, `session`, `operators` or `support` would otherwise write again: its
SQLite store (or, with `postgres`, its Postgres one) and the changes it
keeps, its HTTP server and client, its jobs, its NDJSON streams, its users'
sessions, its operators' credentials, audit, plans and masked personal fields, and its support's
tickets and inbox (`agent-cli help capabilities`, `agent-cli help support`).

A tool depends on it as on agent-help, with
only the features it chose; what it decides is in
`crates/agent-cli-runtime-pure`, which Flux checks. `cargo doc -p
agent-cli-runtime --open` says how; `crates/agent-cli-runtime/tests/bin/notes.rs`
is a tool wired to it.

## Working on this repo

`./gate.sh` is what must pass before a change lands; its comments say each
step. factorium works the backlog and runs it as its fast gate
(`factorium.toml`). Its Flux step, `./verify.sh`, needs Homebrew's
[`sunfmin/tap/flux-toolchain`](https://github.com/sunfmin/flux-toolchain), the
newest the tap has: `brew install sunfmin/tap/flux-toolchain`. The runtime's
`postgres` tests need PostgreSQL at the major version `tests/postgres.sh`
names, which says how to install it.

Last, `./gate.sh` writes the bare sample, `agent-cli new demo`, the full ones on each store, each with `support` and so `session` and `operators`, and one `--in-repo` into a scratch repository's `server/`, into a temp dir and runs each one's own `./gate.sh`: a broken template cannot land.
