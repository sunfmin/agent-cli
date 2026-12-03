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

The rules are the help of the binary `agent-cli` (`crates/agent-cli`): `agent-cli --help` lists them, `agent-cli help all` prints them whole, each topic's Markdown in `crates/agent-cli-rules/src/help/`. The skill, [`skills/agent-cli/SKILL.md`](skills/agent-cli/SKILL.md), is generated from it; after changing the help, rewrite it:

```
AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary
```

`agent-cli new <name>` writes a new tool's skeleton (`agent-cli new --help`), from the templates in `crates/agent-cli-skeleton/templates/`.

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

`crates/agent-cli-runtime` is what a tool with `db`, `serve`, `jobs` or
`stream` would otherwise write again: its SQLite store, its HTTP server and
client, its jobs and its NDJSON streams (`agent-cli help capabilities`). A tool depends on it as on agent-help, with
only the features it chose; what it decides is in
`crates/agent-cli-runtime-pure`, which Flux checks. `cargo doc -p
agent-cli-runtime --open` says how; `crates/agent-cli-runtime/tests/bin/notes.rs`
is a tool wired to it.

## Working on this repo

A tool's pure crates pass Flux, so what agent-help's derives generate does
too: `crates/agent-help-flux` derives them in a crate Flux checks. `./gate.sh` is what must pass before a change
lands: fmt, Flux on every crate that enables it, each required to report
`0 trusted; 0 ignored` (`./verify.sh`, which needs Homebrew's
[`sunfmin/tap/flux-toolchain`](https://github.com/sunfmin/flux-toolchain),
the newest the tap has: `brew install sunfmin/tap/flux-toolchain`. It brings
the `cargo-flux`, `fixpoint` and `z3` it was built with, and nothing here pins
or builds any of them; the Flux crates in `Cargo.toml` are at the revision
`brew info sunfmin/tap/flux-toolchain` names),
clippy, slimfit, truefit and docfit, on the nightly `gate.sh` names. factorium
works the backlog and runs `./gate.sh` as its fast gate (`factorium.toml`).

Last, `./gate.sh` writes the bare sample, `agent-cli new demo`, into a temp dir and runs its own `./gate.sh`: a broken template cannot land.
