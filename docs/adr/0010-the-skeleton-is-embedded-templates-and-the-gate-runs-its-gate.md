# The skeleton is embedded templates, and this repo's gate runs the sample's gate

The owner asked for `agent-cli new` (Felix, 2026-12-04, control-center session), the core skeleton first, `--with` only recorded, every other answer "按推荐".

So each file `new` writes is a template in `crates/agent-cli-skeleton/templates/`, embedded in the binary: the one home of how a new tool's files look. `verify.sh` is not a template: the skeleton embeds this repo's own. What a new tool is pinned to is read at build time from its one home here: agent-help at the commit the binary is built from, Flux at this workspace's revision. The nightly its gate runs on is no pin: the gate reads it from the installed flux-toolchain when it runs (ADR 0016).

`./gate.sh` writes the bare sample, `agent-cli new demo`, into a temp dir and runs its `./gate.sh`, which must be green: a broken template cannot land. The sample takes this tree's agent-help by path, the one line the gate changes, since the commit it pins is not on GitHub until it lands, and cargo fetches a pinned commit even when a `[patch]` replaces it.

The skeleton's Rust is formatted as rustfmt writes it whatever the name's length (a test runs rustfmt on the shortest and the longest), which is why a name is at most 40 characters.

## Considered Options

- **An empty workspace**: an agent would add the first command with no pattern to follow. The sample is minimal but whole: each rule has one place in it.
- **A test of agent-cli running the sample's gate**: every mutant run at promotion would build a workspace. The gate runs it once.
- **Templates written as Rust code (`format!`)**: a file's look would be spread through code; a template reads as the file.
