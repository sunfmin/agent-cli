# `new --in-repo` writes a subdirectory and answers what the root needs

The owner (Felix, 2026-12-04, control-center session) chose one product repository for iMealAgent: "一个产品仓库（monorepo），对照表放在产品仓库里", its backend `server/` made by `agent-cli new`, a root `gate.sh` running each subdirectory's gate, and one `factorium.toml` and `rolesmith.toml` at the root. `new` made only a repository of its own, so run in a subdirectory it made one repository inside another.

So `agent-cli new <name> --dir <repo>/<sub> --in-repo` writes the tool into `<sub>`, missing or empty, of the git repository holding it, and refuses, `not_in_repo`, where there is none. It writes nothing at the root and runs no `git init` or `rolesmith use`; it writes no `factorium.toml` or CI workflow, the root's; it is never released, a product's backend going to no tap. `agent-cli.toml` records `in_repo = true`, which `doctor`, `upgrade` and `add` read: none of the root's files is drift there, and the skeleton they write is the one `--in-repo` writes.

slimfit and docfit keep their configuration and baseline only at a repository's root (`slimfit.toml`, `docfit.toml`, found from git's top, whatever the directory they run in), so `new --in-repo` writes no `slimfit.toml` and runs neither init: each would write at the root. truefit reads its `truefit.toml` in the directory it runs in, so the subdirectory keeps its own and `new` runs `truefit promise` there. The subdirectory's `gate.sh` runs `truefit contract` and `cargo nextest run --workspace` in place of `docfit check` and `slimfit check`, which the root's gate runs once for the whole repository; the findings say what to add at the root: the gate's line, the slimfit suite (`root = "<sub>"`), `docfit init`, factorium.toml's `regenerated` and `[idle]`, and the role.

## Considered Options

- **Leave the tests to the root's `slimfit check`, the subdirectory's gate running none**: no test runs twice, but the subdirectory's gate alone would not say the tool may land, and this repo's gate, which runs it, would test no in-repo skeleton.
- **Write the root's lines into its files**: the root is the product's, holding other tools' lines; `new` writes only where it was sent.

## Consequences

The root's gate runs the subdirectory's tests twice, plainly in its gate and measured in `slimfit check`. The skeleton's version stays 10: a tool of its own gets the same files as before.
