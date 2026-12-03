# A capability is sections of the skeleton's templates, on the runtime, and the gate runs the full sample

The owner (Felix, 2026-12-04, control-center session): "关于异步和长任务的执行也要支持，你看一下要怎么支持", "还有 流式的输入和输出 ……这些是可选的，有些不需要这个就不选", and on upgrades "做对齐升级"; `agent-cli new --with db,serve,jobs,stream` was to wire each choice onto `agent-cli-runtime` at the commit the binary was built from, and this repo's gate to run the full sample's gate.

So each template holds every capability's code in sections, kept or dropped whole by what `--with` chose (`agent-cli-skeleton`'s crate doc says how they are written). A section is whole lines, so a tool's files read as if written for its choice; the templates still read as the files. A capability's code is a pattern, wired as the tool's own would be: `db`'s table `entry`, `db export` and the `doctor` that reads it; `jobs`' `fill`, a job of two checkpointed steps; `stream`'s `count`; `serve`'s `serve`, `help api` and the binary's features `local`, `serve` and `remote`.

The client build, `--no-default-features --features remote`, links no `rusqlite`: the runtime's `job` command and its answers build alone under its feature `job-command`, which the tool's pure crate and binary take, and only the effect crate takes `db` and `jobs`. The full sample's gate runs its real-binary tests in-process, then against its own server on loopback from the client build and from the all-in-one build: the same tests, so the three answer the same.

## Considered Options

- **A template per choice of capabilities**: sixteen copies of each file, edited in step by hand.
- **A capability's code in files of its own only**: `Request`, `Answer`, the clap tree and `handle`'s match are shared, so every capability still edits them.
- **The client taking the runtime's `jobs`**: it brings `db`, and so `rusqlite`, into a build that has no store.
- **The `job` command copied into each tool**: a copy of the runtime, which cannot come back to one home.
- **Every choice's gate run here**: twelve workspaces built and tested in every gate. The bare and full samples run their gates; every choice's Rust is held to rustfmt by `agent-cli`'s tests.

## Consequences

The skeleton's version is 2. A line of a section is formatted as rustfmt writes it whatever else the choice keeps, and whatever the name's length, so no line holds the tool's name where its length could move it; a test runs rustfmt on every choice for the shortest and the longest name.
