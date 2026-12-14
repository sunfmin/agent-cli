# A tool's desc lives in agent-cli.toml and the release checks it and marks agent tools

The owner asked that every tool's `desc`, the one sentence `brew` and `scoop` show, say what the tool does for an agent, checked at release, and that a tool made for agents be marked in its formula: "descs are English, one sentence of what the tool does for an agent, ≤ 80 characters, not starting with its name, no implementation words, no trailing period" ("都写成英文").

A tool is made for agents exactly when its repository holds `skills/<name>/SKILL.md`; and (2026-12-14) the formula also carries `# agent-when: <text>`, the skill's `description` on one line, "its one home; the formula holds a generated copy", a release refused when that description does not begin `Use when`. Homebrew caps `desc` at 80 characters (`MAX_DESC_LENGTH`), so the when-to-use sentence cannot be the `desc`.

So from skeleton 25 `agent-cli new` takes `--desc` and `--when`, and writes no stock sentence for either. `--desc` is recorded in `agent-cli.toml` as `desc`, its one home, beside the other choices `new` records; the binary's `Cargo.toml`, a file of the skeleton that `upgrade` rewrites, copies it, filled from the record, so `upgrade` keeps it. `--when` is written once into the skill, a seed: from then on the skill's `description` is its home, and nothing copies it but the formula `packaging/release.sh` writes.

`packaging/release.sh` reads the `desc` from the binary crate's `Cargo.toml`, as before, so a tool made by hand needs no record of it; it refuses to build, cut or dry-run a release that breaks a rule, naming each, and writes `# audience: agent` and `# agent-when:` as the formula's first lines inside its class only when the skill is there. `packaging/release.sh check`, which every released tool's gate runs, does not check them: a tool that upgrades is not turned red by a sentence it has not been asked to write yet, and its next cut refuses instead, naming the fix.

## Considered Options

- **The `desc` kept only in the binary's `Cargo.toml`**: `upgrade` rewrites that file whole, and would have to read the sentence back out of the file it replaces.
- **The checks in `release.sh check` too**: caught before landing, but every tool made before them goes red on its next `upgrade`, whatever that upgrade was for.
