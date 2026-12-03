# Only a release build outside git must name its commit

agent-cli pins a new tool's agent-help to the commit it is built from, read by `crates/agent-cli-skeleton/build.rs` from git's `HEAD`, or from `AGENT_CLI_COMMIT` where there is no git. Outside a checkout without the variable, every build refused. cargo-mutants builds each mutant in a copy of the tree with no `.git`, so every mutant of the workspace failed to build and was recorded `unviable`: a mutants run here was void unless whoever ran it knew to set the variable: `slimfit check --sample 5` answered all 10 drawn mutants `unviable`, each log ending in build.rs's panic (2026-12-04).

So outside a checkout without `AGENT_CLI_COMMIT`, only a release build (`PROFILE=release`) refuses. Any other build pins the placeholder `unpinned-not-a-release-build-outside-git`, which no tool can fetch: a debug binary built from a tarball writes a tool whose first build fails at agent-help, never one pinned to the wrong commit. `packaging/release.sh` builds with `--release` from a checkout, as before.

## Considered Options

- **A setting of slimfit's suite for the mutants run's environment**: slimfit has none. It would need a slimfit change before this repo's mutants could run, and every runner of cargo-mutants other than slimfit would still need to know the variable.
- **Set `AGENT_CLI_COMMIT` in the gate or the promotion's worker**: the same knowledge kept by whoever runs a mutant, which is how the runs went void.
- **A placeholder for every build outside git**: a released binary could then pin nothing, and the guarantee is the release's.
