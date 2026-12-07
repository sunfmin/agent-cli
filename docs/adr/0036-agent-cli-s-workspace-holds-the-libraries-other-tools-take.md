# agent-cli's workspace holds the libraries other tools take, beside its own crates

`agent-cli help crates` asks a tool for pure crates, one effect library crate holding `handle`, and one thin binary crate. `agent-cli doctor` reads this workspace as having two effect library crates, `agent-cli-runtime` and `agent-help-derive`. Neither is this tool's effect crate: both are libraries other tools take from here, pinned by commit. The binary agent-cli depends on no runtime, and what it does to the world (git, the programs it runs, the files it writes) is in its own crate's library, `crates/agent-cli/src/`.

So agent-cli departs from `crates`, declared in its `agent-cli.toml`: the workspace is split by who takes each crate, not into one tool's three parts.

## Considered Options

- **Fold `agent-help-derive` into another crate**: cargo lets a proc-macro crate export nothing but its macros, so neither `agent-help` nor the runtime can hold it. What it decides is already in `agent-help`, which Flux checks.
- **Fold the runtime into a pure crate or the binary's**: it opens stores and sockets, so it is not pure, and a tool would take all of agent-cli to get a store.
- **`doctor` counts no proc-macro crate as an effect crate**: the finding would go, but only because the runtime would then pass for agent-cli's own effect crate, which it is not.

## Consequences

A departure silences the whole rule here: `doctor` no longer says when `crates/agent-cli/src/main.rs` grows past its one call, or when another effect library crate joins the workspace. Other tools are held to `crates` as before.
