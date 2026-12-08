# The skeleton's root manifest gives only what a member takes

The root `Cargo.toml` gave `schemars` to every tool with a store or `serve`. A tool whose own member manifests take none had cargo warn of an unused workspace dependency on every command, and could not act on it: deleting the line edits a generated file (ADR 0014), and making the root its own stops `upgrade` from moving its pins.

So the root `upgrade` and `add` write gives in `[workspace.dependencies]` only what a crate of `crates/` takes from the workspace: each member still the skeleton's read as they write it, every other as the tree holds it. `doctor` reads the root the same way, so one that gives more, or less than a member now takes, is its `skeleton` finding, cleared by `upgrade`. A member's diff that takes a dependency says to run `upgrade` after it. The rule is for every line of the root, not `schemars` by name.

A tool made by hand is read against the whole root, since `upgrade` writes nothing for it.

## Considered Options

- **`schemars` named in the core's manifest, not in the workspace**: a tool whose own core takes it from the workspace would stop building at its next `upgrade`, and any other line a tool leaves untaken would still warn.
- **A warning silenced by a lint setting in the root**: it would hide the lines a tool's own root leaves unused too.
