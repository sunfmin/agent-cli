---
# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary`.
name: agent-cli
description: Use when a task builds or designs a new CLI or command-line tool, whatever it does and whether or not it mentions agents or Rust; adds a subcommand to a Rust CLI, or changes or fixes its code, tests or gate.sh; decides a CLI's output, errors, help or release; bumps a tool's agent-cli pin; or meets a gate red because Cargo.toml pins Flux (flux-rs) at another revision than flux-toolchain was built from. It says how every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Load it together with any general design skill, since it fixes the language and structure those leave open.
---

# `agent-cli`

How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.

An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool. A new tool starts from `agent-cli new`: run `agent-cli new --help` first.

What you would open agent-cli's repository for is here: moving a tool's pin, and what changed between two, [bump](help:bump); moving to a newer Flux, "When the toolchain moves" in [flux](help:flux); a file of the skeleton as it is written, such as the `release.sh` and `factorium.toml` a tool without a `cut` copies from, "To read the skeleton" in `agent-cli new --help`; the libraries' API at the commit a tool pins, "The libraries' API" in [capabilities](help:capabilities); what `doctor` reads for each rule, `agent-cli doctor --help` and [alignment](help:alignment).

`agent-cli` answers its help in Markdown on stdout rather than as a JSON object: the one exception it makes to [the output contract](help:output). Every other command answers one JSON object. A failure is one JSON object, `{"error": "…"}`, and exit 1. Its skill is this whole manual, not a few lines sending the agent here, so an agent without the tool installed still has every rule.

## Usage

```
agent-cli [COMMAND]
```

## Commands

### Run by the agent

#### `agent-cli new`

Writes a new tool's skeleton: a cargo workspace whose `./gate.sh` is green as written.

Run it once per tool, before any of its code: it is the one home of how a new tool is set up, its gate, its fits, its release and its agents' role. It reads whether `--dir` exists and what it holds, and writes the skeleton there: `crates/<name>-core`, a pure crate Flux checks, holding the `Request`, the `Answer`, an exit code bounded by its constructor and the refusal codes; `crates/<name>-service`, holding `handle`; `crates/<name>`, the binary, with one command, `doctor`, and `--version`, its help on agent-help pinned to the agent-cli commit this binary was built from, and a test of the real binary; the workspace's Flux crates pinned at the revision the installed `sunfmin/tap/flux-toolchain` was built from, which its `verify.sh` requires, or, with none installed, at this agent-cli's own; `gate.sh`, which runs `docfit check`, `truefit check`, `slimfit check` in place of the tests, the doctests, and, unless `--no-release`, `packaging/release.sh check`, the all-in-one build compiled for Linux and Windows; `verify.sh`; and, unless `--no-release`, `packaging/release.sh`, agent-cli's own, which builds the five platforms of [release](help:release) for the tool `agent-cli.toml` names. Each of these is headed `agent-cli skeleton <version>, <hash>: agent-cli upgrade rewrites this file while the hash matches the rest of it; delete this line to keep your edits.`, the hash of what it holds: `agent-cli upgrade` and `add` rewrite it while it holds that, and never once the tool deletes the line to make it its own, which is how a tool edits one.

It also writes seeds, the tool's own from the start, which `upgrade` never writes: `agent-cli.toml`, recording the name, `--with`, `--no-release` and the skeleton's version, 31; `.gitignore`; `factorium.toml`, whose `[gate]` runs `./gate.sh` with the fits' baselines `regenerated`, whose `[idle]` runs the fits' and `agent-cli next --all`, and, unless `--no-release`, whose `[cut]` runs `packaging/release.sh prepare` as its step and `publish` as its `wait` for the formula `sunfmin/tap/<name>`; `slimfit.toml`, with the mutants at promotion; `truefit.toml`; `README.md`, from the name and `--with`, and `skills/<name>/SKILL.md`, which sends an agent to `<name> --help`, both registered by `docfit init` under `readme` and `skill`; and `.github/workflows/gate.yml`, which runs `./gate.sh` on macOS with the fits installed from Homebrew's `sunfmin/tap` at `TAP_REV`, the commit this machine's tap is at.

Then, in `--dir`, it runs: `git init` (branch `main`); `rolesmith use felix/rust-cli-coder --into claude-code`, which records the role in `rolesmith.toml` at the revision this machine's source has now; `docfit init`; `slimfit init`, which builds and measures the tool's tests; and `truefit promise`; then it stages every file, committing none. It takes no step outside the machine: no push, no repository, no factorium checkout. Run the tool's `./gate.sh` next, then add its commands by the pattern of `doctor`, and of each capability's pattern.

It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…"}]}`: every file it wrote, and what the new tool still lacks, each with its fix: the drift `agent-cli doctor` would find in it, a `TAP_REV` it could not read, a Flux revision it found no installed toolchain for, each program its gate runs that this machine lacks, each fit and each tool `slimfit doctor` finds the suites of its `slimfit.toml` run, with the line that installs it, each capability's pattern, then each program that failed or is missing, with what to run by hand, and each promise truefit finds to mark. It asks nothing and installs nothing: every choice is an argument. With `--dry-run` it writes nothing to `--dir` and runs none of the programs that set the tool up, but still asks `slimfit doctor`, in a scratch repository it removes, and answers the same but for what those programs would find.

It may refuse, naming every fault at once, writing nothing, and exiting 1 with `{"error": "…", "faults": [{"code": "…", "message": "…", "fix": "…"}]}`, each code one of:

- `bad_name`: The name is not one a tool can have: lowercase ASCII letters, digits and single `-` between them, starting with a letter, at most 40 characters, since it names the binary and its crates.
- `unknown_capability`: `--with` names a capability there is not: the capabilities are `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators` and `support`.
- `two_stores`: `--with` names both stores, `db` and `postgres`, or `add` adds one to a tool that has the other: a tool has one store, its migration steps written in one SQL dialect. Choose `db`, SQLite, for data on the machine the tool runs on, or `postgres` for many servers sharing one database.
- `not_empty`: The target directory exists and holds something: `new` writes only into a directory that is missing or empty, so it never overwrites anything.
- `not_a_directory`: The target is a file, not a directory.
- `no_skeleton`: `add` and `upgrade` found no `agent-cli.toml` recording a `skeleton`: they rewrite only what `agent-cli new` wrote, and `agent-cli doctor` answers what a tool made by hand lacks.
- `newer_skeleton`: `agent-cli.toml` records a skeleton newer than this agent-cli's, 31: upgrade agent-cli first.
- `no_name`: Neither `agent-cli.toml`'s `name` nor the workspace's first member, `crates/<name>`, names the tool.
- `not_in_repo`: `--in-repo`, and the target directory is in no git repository: `--in-repo` writes into a subdirectory of an existing one.
- `bad_desc`: `--desc` is not one line free of `"` and `\`: `agent-cli.toml`, the binary's `Cargo.toml` and the formula each quote it as it is.
- `bad_when`: `--when` is not one line: it is the skill's `description`, on its frontmatter's line.

With `--in-repo`, `--dir` is a subdirectory, missing or empty, of an existing git repository, such as a product repository's `server/`, and the tool is never released: `agent-cli.toml` records `release = false` and `in_repo = true`. What a repository has one of stays the root's: it writes no `factorium.toml`, `slimfit.toml` or `.github/workflows/gate.yml`, and runs no `git init`, `rolesmith use`, `docfit init` or `slimfit init`, since slimfit and docfit keep their configuration and baselines only at the root. Its `gate.sh` runs alone in `--dir`, with `truefit check` and `cargo nextest run --workspace` in place of `docfit check` and `slimfit check`, which the root's gate runs once for the whole repository. It runs `truefit promise` in `--dir`, stages only `--dir`'s files, writes nothing outside `--dir`, and answers as findings what the root needs: the line its `gate.sh` runs, the suite of its `slimfit.toml`, `docfit init`, the baselines its `factorium.toml` regenerates and what its `[idle]` runs, and the role in its `rolesmith.toml`.

`--with` writes each capability's code on agent-cli-runtime, pinned to the same commit, around a pattern to replace, each a finding naming the topic to follow: `db`, the migration steps of one table, `entry`, `add`, a write with `--dry-run` that appends its change, `get` and `db export`, reads that answer the store's cursor, `changes`, which answers the changes after one, `--follow` a stream, and a `doctor` that reads it; `postgres`, the same on Postgres in place of SQLite, for many servers sharing one database, `--db` its connection string, its write locking the table before it reads, `tests/postgres.sh`, agent-cli's own, which finds, starts and stops a throwaway cluster, a cluster of its own for each test, `.config/nextest.toml`, capping how many of them run at once, and a gate that says once when this machine lacks the Postgres it names; `serve`, `serve`, `help api`, `help openapi` and the binary's features `local`, `serve` and `remote`, whose client build, `--no-default-features --features remote`, has no store, and a gate that runs the tests against a server from it and from the all-in-one build; `jobs`, `fill`, a job of two checkpointed steps, and `job`; `stream`, `count`, which reads stdin. A kill midway leaves `--dir` as it was: the files are written beside it, then moved there whole.

To read the skeleton (how it words its `gate.sh`, `verify.sh`, `packaging/release.sh` or `factorium.toml`, how it wires a capability into `handle` and the binary, and tests it), write one in a scratch directory with only the system's programs on `PATH`: `env PATH=/usr/bin:/bin "$(command -v agent-cli)" new demo --desc "Demonstrates the skeleton" --when "Use when reading the skeleton" --dir "$(mktemp -d)/demo" --with db,serve`. It writes every file in under a second, building nothing: the fits, rolesmith and brew are not found, each a finding to ignore there, and its Flux pin is this agent-cli's own. `written` lists the files; delete the directory once read.

##### Usage

```
agent-cli new [OPTIONS] --desc <SENTENCE> --when <USE WHEN …> <NAME>
```

##### Arguments

- `<NAME>`: The tool's name: its binary's, and its crates' prefix, such as `plans`.
- `--desc <SENTENCE>`: What the tool does for an agent, the one sentence `brew` and `scoop` show: English, at most 80 characters, not starting with its name, without implementation words, no period at its end, as [release](help:release) says. `agent-cli.toml` records it as `desc`, its one home, and the binary's `Cargo.toml` copies it.
- `--when <USE WHEN …>`: When an agent should reach for the tool, beginning `Use when`: `skills/<name>/SKILL.md`'s `description`, its one home after, which the release copies into the formula.
- `--dir <PATH>`: Where to write it, a directory that is missing or empty; `./<name>` when not given.
- `--with <CAPABILITY,…>`: The capabilities the tool chooses, comma-separated: `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators`, `support`; `db` and `postgres` are its store, one or neither; `jobs` brings `db` unless it has `postgres`; `session`, `operators` and `support` bring `serve`, and `db` unless it has `postgres`; `support` brings `session` and `operators`.
- `--dry-run`: Writes nothing: decides as the command would, and answers what it would write.
- `--no-release`: The tool is not released: `agent-cli.toml` says `release = false`, and it writes neither `packaging/release.sh` nor `factorium.toml`'s `[cut]`.
- `--in-repo`: `--dir` is a subdirectory of an existing git repository, such as a product repository's `server/`: it writes the tool there, never released, and answers what the repository's root needs as findings, writing nothing outside `--dir`.

#### `agent-cli add`

Adds one capability to a tool `agent-cli new` made: what `upgrade` does, with the capability chosen too.

It reads the tool's repository at `--dir`, `.` when not given, and rewrites whole each file of the skeleton still headed as the skeleton's with what `agent-cli new --with` its capabilities and this one writes, then adds the capability to `agent-cli.toml`. A file the tool made its own is never written: each that the capability's sections change is a finding naming it, with `"diff"` beside its `finding` and `fix`, what those sections change in what `agent-cli new` writes there, a unified diff from the repository's root that `git apply` takes while the file is still as `new` wrote it but the header. `jobs` brings `db` unless the tool has `postgres`. Run again, it writes nothing more. It answers as `upgrade` does, and refuses as it does, or with `unknown_capability`, or with `two_stores` when it adds one store to a tool that has the other.

##### Usage

```
agent-cli add [OPTIONS] <CAPABILITY>
```

##### Arguments

- `<CAPABILITY>`: The capability: `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators` or `support`.
- `--dir <PATH>`: The tool's repository; `.` when not given.
- `--dry-run`: Writes nothing: decides as the command would, and answers what it would write.

#### `agent-cli upgrade`

Brings a tool `agent-cli new` made to this agent-cli's skeleton, 31, and its pins.

It reads the tool's repository at `--dir`, `.` when not given; for a tool whose `agent-cli.toml` says `in_repo = true`, the subdirectory `new --in-repo` wrote, as that writes it, never the repository's root. Each file of the skeleton still headed `agent-cli skeleton <version>, <hash>: …` with the hash of what it holds, or headed so by a skeleton before 24 (`generated by agent-cli, do not edit: skeleton <version>, <hash>`), or missing, it rewrites whole as `agent-cli new` writes it now, agent-help and agent-cli-runtime pinned to the commit this binary was built from and Flux at the installed toolchain's revision, as `new` pins it, a root `Cargo.toml` giving in `[workspace.dependencies]` only what a member manifest takes (`<dep>.workspace = true`), so cargo warns of none unused: after a member takes one more that the skeleton's root can give (`schemars`), run it again; then, if it wrote any, or a file of the tool's own took what this skeleton changes there, it records the skeleton's version in `agent-cli.toml`, unless a file of the tool's own (a seed among them) still lacks what this skeleton changes there against the older one, as `"diff"` below shows it: the record keeps the older skeleton then, the diff's base, so the finding stands on the next run, the pin moved or not. A file whose rest under its header is what this skeleton writes is current whatever skeleton and hash its header names, but for the old header's words, which it rewrites, and one whose rest is what it writes at the pins the tool holds, as a pin set by hand leaves it, or what the tool's older skeleton wrote at those pins, read from the commit its `Cargo.toml` pins agent-help to back as `"diff"` below reads it, whatever skeleton that pin's own commit writes, is still the skeleton's and is rewritten at this binary's: a raise that changes nothing the tool's capabilities and pins write, such as a template of a capability it lacks, writes nothing, `agent-cli.toml` included. A file made by a skeleton before the header (1 and 2) counts as the skeleton's while it is what this skeleton writes, but the header, at the pins it holds. A file the tool made its own, and one edited under its header, is never written: each is a finding, one edited under its header always, as `doctor`'s `edited` names it, and so is a manifest of its own, unheaded, that pins agent-cli's crates to another commit, and one that pins a flux-rs.git dependency at another revision than the installed flux-toolchain was built from, which `verify.sh` requires, its fix the `rev = "…"` to write there, then `cargo update --workspace`, and each dependency a member manifest of the skeleton's takes from the workspace (`<dep>.workspace = true`) that a root `Cargo.toml` of the tool's own lacks in `[workspace.dependencies]`, its fix the line to add as the skeleton's root writes it (`schemars = "1"`), and each dependency a member manifest of the skeleton's no longer takes as this skeleton writes it that a source of the tool's own in that crate still uses (`<dep>::`, `use <dep>`), naming the manifest, the dependency and those sources, its fix to drop the uses or to make the manifest the tool's own and keep the dependency there. Each file is written beside itself, then moved over it; `agent-cli.toml` last, so a kill midway leaves a tool the next run finishes.

A file of the tool's own at an older skeleton, or one edited under its header, comes with `"diff"` beside its `finding` and `fix` when this machine holds the agent-cli commit the tool's `Cargo.toml` pins agent-help to, in one of cargo's clones of agent-cli (`$CARGO_HOME/git/db/agent-cli-*`, there once the tool was built here): what this skeleton writes there against what the older skeleton's templates wrote, each as the newest commit that changed it holds it, from that commit back along its first parents, among those whose `crates/agent-cli-skeleton/src/lib.rs` names that skeleton or an older one (a pin set by hand may name a commit of a newer skeleton), for the tool's capabilities and at the pins it holds, a unified diff from the repository's root that `git apply` takes while the file is as the older skeleton wrote it but the header. A file the two write the same is then no finding. Without that commit, each such file is a finding without a diff, its fix the `agent-cli new` that writes it now. A seed `new` wrote, the tool's own from the start (`.github/workflows/gate.yml`, `README.md`, `.gitignore`, …), is never written either, `agent-cli.toml` aside: it is a finding with `"diff"` where this skeleton changed what the older one wrote there, read from that commit the same way, and no finding where the two write it the same or without that commit. A file of the tool's own that holds what `"diff"` changes, each hunk's new side somewhere in it and none of its removed lines with their context, took it: no finding. One that took it but does not hold each hunk as written, applied by hand beside context of its own or in its own words (a line worded otherwise, a command of its own in place of the skeleton's), is recorded as taking it in `agent-cli.toml`: a `[[taken]]` with `file = "<its path>"` and `skeleton = <this skeleton>`, which each such finding's `fix` names beside `git apply`, and which `upgrade` then reads as taken: no finding, and a change the tool took, as above. `add` reads none: a capability's change is taken only as written.

It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…", "diff": "…"}]}`, `diff` only where it says, nothing written when the tool is current. With `--dry-run` it writes nothing and answers the same. It may refuse, writing nothing and exiting 1 with `{"error": "…", "faults": [{"code", "message", "fix"}]}`, each code one of:

- `bad_name`: The name is not one a tool can have: lowercase ASCII letters, digits and single `-` between them, starting with a letter, at most 40 characters, since it names the binary and its crates.
- `unknown_capability`: `--with` names a capability there is not: the capabilities are `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators` and `support`.
- `two_stores`: `--with` names both stores, `db` and `postgres`, or `add` adds one to a tool that has the other: a tool has one store, its migration steps written in one SQL dialect. Choose `db`, SQLite, for data on the machine the tool runs on, or `postgres` for many servers sharing one database.
- `not_empty`: The target directory exists and holds something: `new` writes only into a directory that is missing or empty, so it never overwrites anything.
- `not_a_directory`: The target is a file, not a directory.
- `no_skeleton`: `add` and `upgrade` found no `agent-cli.toml` recording a `skeleton`: they rewrite only what `agent-cli new` wrote, and `agent-cli doctor` answers what a tool made by hand lacks.
- `newer_skeleton`: `agent-cli.toml` records a skeleton newer than this agent-cli's, 31: upgrade agent-cli first.
- `no_name`: Neither `agent-cli.toml`'s `name` nor the workspace's first member, `crates/<name>`, names the tool.
- `not_in_repo`: `--in-repo`, and the target directory is in no git repository: `--in-repo` writes into a subdirectory of an existing one.
- `bad_desc`: `--desc` is not one line free of `"` and `\`: `agent-cli.toml`, the binary's `Cargo.toml` and the formula each quote it as it is.
- `bad_when`: `--when` is not one line: it is the skill's `description`, on its frontmatter's line.

##### Usage

```
agent-cli upgrade [OPTIONS]
```

##### Arguments

- `--dir <PATH>`: The tool's repository; `.` when not given.
- `--dry-run`: Writes nothing: decides as the command would, and answers what it would write.

#### `agent-cli doctor`

Answers how a tool's repository has drifted from the current rules, each finding with its fix.

It reads the repository at `<dir>`, `.` when not given, and writes nothing. A tool `agent-cli new` made is read from its `agent-cli.toml` and its skeleton's headers, one it made `--in-repo` (`in_repo = true`) as a subdirectory whose repository's root keeps its own factorium.toml, rolesmith.toml and the fits slimfit and docfit, none of them drift; one made by hand from its files: its `gate.sh`, its manifests, `verify.sh`, `README.md`, `skills/` and `packaging/`. Without `agent-cli.toml`, the name its `record` fix and its `skill` finding give is the tool's binary's: the first `[[bin]]`'s `name`, else the package that has `src/main.rs`, never a pure crate's (`[package.metadata.flux]`); of two or more such packages, the one whose name prefixes every pure crate's (`x` of `x-core`), and when none or several do, the fix names none and lists them. Either way it reads the sources of each pure crate, for the refinements of the tool's own, and whether each crate has `src/main.rs` or `src/lib.rs`, for how the tool splits into crates, and the sources of every crate, for where its `Request` and `handle` are. A rule the tool keeps otherwise is no finding once `agent-cli.toml` declares it, `[[departure]]` with `rule = "<code>"` and `adr = "<the decision record's path>"`, a file of the repository ([alignment](help:alignment)).

It answers `{"findings": [{"rule": "…", "finding": "…", "fix": "…", "files": ["…"]}], "counts": {"<rule>": n}}`, exit 0 whatever it finds, each rule one of:

- `record`: The repository has no `agent-cli.toml`, the record of the tool's name, capabilities, release and departures.
- `skeleton`: A file of the skeleton is missing, or still as an older skeleton or pin wrote it, or is a root `Cargo.toml` that gives other workspace dependencies than the members take: `agent-cli upgrade` rewrites it.
- `edited`: A file headed as the skeleton's was edited under its header, its rest what this skeleton writes neither at this agent-cli's pins nor at the tool's, so `agent-cli upgrade` neither rewrites it nor counts it the tool's own.
- `pin`: A manifest the tool owns pins agent-help or agent-cli-runtime to a commit other than this agent-cli's, or a flux-rs.git dependency at a revision other than the one the installed flux-toolchain was built from, which `verify.sh` requires and `agent-cli new` pins: `agent-cli upgrade` rewrites neither, its fix the `rev = "…"` to write.
- `workspace_dependency`: A manifest of the skeleton's takes a dependency from the workspace (`<dep>.workspace = true`) that the root `Cargo.toml`, the tool's own, lacks in `[workspace.dependencies]`, so the tree does not build.
- `dropped_dependency`: A manifest of the skeleton's, as this skeleton writes it, takes no dependency that a source of the tool's own in its crate (`src/`, `tests/`) still uses (`<dep>::`, `use <dep>`), so the crate does not build: an older skeleton took it there.
- `gate`: There is no `gate.sh`, the one definition of "may land".
- `nightly`: `gate.sh` sets `RUSTUP_TOOLCHAIN` to a nightly written in by hand, not the one the installed flux-toolchain names, which `./verify.sh --toolchain` prints: two nightlies in one gate, the hand's never moving.
- `flux`: No crate enables Flux (`[package.metadata.flux]`), or there is no `verify.sh` to run it.
- `refinement`: A pure crate (`[package.metadata.flux]`) refines none of the tool's own decisions: every `#[flux_rs::sig]`, `spec`, `refined_by` and `invariant` in it is the skeleton's, so Flux proves no bound, count, transition or refusal of the tool's.
- `crates`: The workspace departs from its crates, pure ones, one effect library crate (a `src/lib.rs` with no `src/main.rs`, not `[package.metadata.flux]`) holding `handle`, and one binary crate whose `src/main.rs` only calls into a library: a binary crate with no effect library crate apart from it, so it holds the effect code (of several binary crates, the one whose name prefixes every pure crate's, `x` of `x-core`, the one whose name the tool takes; when none or several do, all of them, none named alone); more than one effect library crate; or a `src/main.rs` that declares a module or a function beside `main`. Read from the manifests and `src/`, without a build.
- `handle`: The command is not data through one function: no pure crate (`[package.metadata.flux]`) defines a `Request` (`struct` or `enum`) with serde derives, or no `fn handle(` outside the pure crates takes it; with `serve` in `agent-cli.toml`, a `Request` wraps an untyped JSON map or value (`struct Request(Map<…>)`), or a source builds a command line from a request for clap to parse again (`try_get_matches_from` fed from one); with `operators`, an `impl Operated for` names a type other than a pure crate's `Request`, or there is none. Read from the sources, without a build; a tool with no binary crate is left to the other rules.
- `fit`: `gate.sh` does not run one of the fits, slimfit, truefit and docfit, on a line that is no comment; in a subdirectory of an existing repository (`in_repo = true` in `agent-cli.toml`), truefit, since slimfit and docfit run from the repository's root. Or it runs truefit but no `truefit check`, truefit's one step in a gate in place of `truefit contract` and `truefit promise`; or its guard before `truefit check` (`printf '%s\n' <floor> "$truefit_has"`) lets pass a truefit older than the one this agent-cli asks for. A `gate.sh` still the skeleton's is left to `upgrade`, which rewrites it.
- `model`: `truefit.toml` declares a `[[model]]`, and the stage `agent-cli help gate` names for it runs no `truefit model`: the script `factorium.toml`'s `[gate] slow` names, or `gate.sh` where there is no `[gate] slow`; or `factorium.toml`'s `[gate] regenerated` lists no `.truefit/models/*.json`, the record each run rewrites. With no `factorium.toml`, `gate.sh` is the stage and no `regenerated` is asked for.
- `help`: No manifest depends on agent-help: the help is not the manual.
- `readme`: There is no `README.md`.
- `skill`: There is no `skills/<name>/SKILL.md`.
- `release`: The tool is released, and there is no `packaging/release.sh`; or the `packaging/release.sh` it owns (not headed as the skeleton's) has no `case` arm for a mode `agent-cli help release` names, `build`, `check`, and `serves` with `serve` in `agent-cli.toml`, or runs `cargo xwin` on a line that is no comment outside a function that sets `XWIN_CACHE_DIR`, a cache of the tree's own as the skeleton's `xwin()` gives it, a run spelled so or composed (`cargo $b` with `b="xwin build"` in the script, `cargo $(f …)` with a function `f` that echoes `xwin build`; `cargo "$@"` and a variable set from another are not read); or, with a `skills/<name>/SKILL.md`, it names no `# agent-when:` or no `Use when`, read as a script that neither writes the formula's agent lines nor checks the skill's description; or the `gate.sh` it owns runs no `packaging/release.sh check`. With `release = "macos"` in `agent-cli.toml`, macOS released alone, neither is asked for `check`.
- `state`: A source of the tool answers `changed` (a field `changed: bool`, but one of a row, a struct the sources hold only as the element of another answer's `Vec`; a key `"changed":` but one whose value is a number literal, a `.len()`, a `.count()`, a local the source binds by `let` to no bool, or a field, `w.new.changed`, that structs of the tool's sources, of any crate, declare and none as a `bool`), and no source builds an `undo` or an `irreversible`, or no command takes `--dry-run`, which every write answers and takes.
- `changes`: A tool with a store mounts no `changes` command (no `ChangesCommand`, no `Changes::answer`, no variant `Changes` of a clap `Subcommand` enum), or a function of it, its tests aside, commits a transaction (`.commit()?` or `.commit().map_err(`) and appends no change (`.append(`, `changes::Log`): its write changes the store and leaves a gap in every caller's `changes`. A tool has a store when `agent-cli.toml` records `db` or `postgres`, or a source of it, comments and strings aside, opens the runtime's store (names `db::Store` or `pg::Store`) or mounts `changes`. A driver alone (`rusqlite`, `postgres` in a manifest) makes none: a tool may be a client of another tool's store (a deployer, a migrator, a backup), whose `changes` that tool mounts. Nor does an event log of the tool's own, kept on a driver and not through the runtime's store: its log is its history, and `changes` is the runtime store's; such a tool is not asked to mount it. A schema migration is no write: a function that sets the store's version (`PRAGMA user_version` on SQLite, the `store_version` row on Postgres), as the runtime's own migration does, needs no append. Nor is a wipe: a function that takes `Store::wiped_tables()` and deletes rows (`DELETE FROM`) empties `changes` with the tool's tables, and an append would write the user's data back into it.
- `compose`: A source of the tool parses JSON from stdin other than through `agent_cli_runtime::input`, the one reader of another command's answer, so its kind, version and fields go unchecked.
- `remote_shell`: A source of the tool runs a program that carries bytes to another machine, a remote shell or copy (ssh, scp, sftp, rsync): another machine is its caller's to reach, through a pipe or the tool's own `serve`.
- `departure`: A `[[departure]]` names no rule of this table, or its `adr` is no file of the repository: it declares nothing.
- `taken`: A `[[taken]]` names no file of the repository, or no `skeleton`, or one newer than this agent-cli writes: it records nothing.
- `untaken`: A file of the tool's own (unheaded, a seed among them), of a tool at an older skeleton, lacks what this skeleton changes there against the one the tool records, as `agent-cli upgrade --dry-run` answers it with its `diff`: read from the template of the older skeleton at the commit the tool's `Cargo.toml` pins agent-help to, where this machine holds it. It is none once the file holds that change, each hunk with its context, or `agent-cli.toml` records it taken (`[[taken]]` with the file and this skeleton): in the file's own words, or applied by hand beside context of the file's own, which leaves this finding until it is recorded. Where the older template is not at hand, so `upgrade` says only that the skeleton may change the file, it is none: no diff says what it lacks.

Whether a tool `agent-cli new` made is current is its files' to say, not the skeleton `agent-cli.toml` records: a file whose rest under its header is what this skeleton writes for the tool's capabilities and pins is no `skeleton` finding, whatever skeleton and hash its header names, and no `edited` one: one whose rest is what this skeleton writes at the pins the tool holds, or what the tool's older skeleton wrote at them where this machine holds that skeleton's templates (as `upgrade --help` says), is a `skeleton` finding, fixed by `agent-cli upgrade`, never `edited` nor `pin`; a manifest headed as the skeleton's is never `pin`, its pin the skeleton's to move, and one edited under its header is `edited` alone. So a raise that changes nothing the tool has turns no tool red.

##### Usage

```
agent-cli doctor [DIR]
```

##### Arguments

- `[DIR]`: The tool's repository; `.` when not given.

#### `agent-cli next`

Answers the drift `agent-cli doctor` finds as tasks, in the form factorium's idle work files.

It reads what `doctor` reads and writes nothing; agent-cli never files an issue itself. A task is one change that lands alone: one per finding, but the skeleton's, which one `agent-cli upgrade` clears, so they are one task. It answers `{"by": "agent-cli <version>", "task": {…} or null, "counts": {"<kind>": n}, "next": "…"}`, with `--all` `"tasks": […]` in place of `task`. A task has `kind`, `drift-<rule>`, `summary`, `files`, `evidence` (its findings), `steps` and `accept`.

##### Usage

```
agent-cli next [OPTIONS] [DIR]
```

##### Arguments

- `[DIR]`: The tool's repository; `.` when not given.
- `--all`: Every one, not only those the command answers without it: its text says which.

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

A tool is one workspace: pure packages decide, one effect package acts, a thin binary carries the command to it.

- **Pure packages**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. None is published.
- **One effect package**, a library holding `handle(Request) -> Answer` ([handle](help:handle)). It reads the world, asks the pure packages what to do, and does it.
- **One binary package**: parse, `Request`, the transport, `Answer`, print, exit code ([serve](help:serve)).

#### Pure and effect

- A package is pure or it is not: no package is mostly pure. When a change would put I/O in a pure package, the effect package reads it and passes what it read in as an argument.
- A bound is a type whose only constructor checks it (a key's length, a value's size, a version from 1); every later function takes the type, so nothing out of bounds gets past the edge.
- When a format is small (a file format, a number kind), own its reader in a pure package rather than depend on a library the prover cannot check ([the prover](help:flux)), and record why in a decision. Refuse past a fixed width (`too_large`) rather than add a big-number dependency or wrap.
- A reader the effect package feeds a chunk at a time lets it choose: whole below a threshold, streamed above, never stdin read to its end at once.
- The answer is written so that a broken pipe is a quiet end: a reader may close early, and the tool neither crashes nor prints to stderr then.

#### Deep packages

- A pure package earns its place by depth: much deciding behind few functions, where its interface is all a caller must know, refinements, call order and refusals included.
- Run the deletion test: were the package gone, would every caller re-check what its refinements now carry? If not, it only passes through; fold it into its caller.
- When a package's shape is in question, design it twice: sketch two unlike interfaces (the fewest functions; the effect package's commonest call made one line) and keep the one whose refinements stay smallest while callers need nothing more.

#### Dependencies

Dependencies stay few: the argument parser, the help library, JSON, and, for a tool that chose a capability, the runtime with that capability alone ([capabilities](help:capabilities)).

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled. That module is a real seam, filled twice, by the command and by its stand-in on `PATH`, so it needs no interface: an interface or generic with one filler is indirection, not a seam.

#### In Rust

The workspace is one cargo workspace in Rust, and each package a crate: the pure crates, each `publish = false`, the effect crate and the binary crate, whose cargo features choose the build. `main.rs` is one line calling `main(args) -> ExitCode`. A workspace split otherwise is drift, `crates` ([alignment](help:alignment)).

- A reader fed a chunk at a time never calls `read_to_end` on stdin.
- The answer is written with `writeln!` on `stdout().lock()`, a broken pipe a quiet end: `println!` panics, exit 101, when the reader closes early.
- The dependencies are `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`, and, for a tool that chose a capability, `agent-cli-runtime` with that capability's feature, which brings `rusqlite` and `ureq`. No async runtime: no `tokio`. A small format's reader is owned rather than taken from a crate Flux cannot check.
- The module that runs another CLI needs no trait: a trait or generic with one filler is indirection.

### `agent-cli help flux`

Every function of every pure package is checked by a prover of refinement types.

A pure package opts in to the prover, and the gate requires every function of every such package proved, none exempted. A tool that does not use the prover yet is moved onto it by a change of its own, never as a side effect of another.

#### What to refine

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- Know its edge. The prover proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value.
- The proof starts at what the effect package reports, not at the world: refine what crosses into the pure package, and let the effect package refuse what does not fit.
- Let the type that knows a limit make what depends on it: an index refined by a row's width, made only by the header that has that width, needs no bounds check where it is used; a conversion that takes a value refined by its kind cannot be written across kinds.
- State a struct's rule as its invariant (an id below the next id, a version that moves up by exactly one) and let only one method change it.
- What the prover cannot say, say with a property test, its strategy started at the edges random input rarely reaches (a bound, a DST transition found from the zone's offsets), or a broken rule stays green.
- Write the refinement before the body that meets it, and run the prover to see it refuse the code as it stands, or a broken body (a limit one past, an empty value let through, swapped arms, a missing item answered `Ok`): a refinement never seen to fail proves nothing new.
- Refine the tool's own decisions, not only the skeleton's exit code: a pure package whose every refinement is the skeleton's is drift, `refinement`, which the generator's `doctor` names with the package's public functions. "Every function checked" then proves only that nothing overflows. Refine what the tool decides: a limit, a count, a transition, a refusal. A tool that keeps this rule otherwise declares it as a `[[departure]]` ([alignment](help:alignment)).
- Where the prover knows no length of a text, bound the text by a type whose only constructor checks it, refined by its length.
- The prover may not infer a relation between two counters a loop moves (`open + done == i`): keep one counter and derive the other (`len - finished`).

#### When a function does not verify

No exemptions. Never exempt a function from the prover, never move a function out of a pure package to escape the check, and never edit the gate or the prover's run to accept an exemption: an exempted function is unproved while the gate says otherwise. Never hide code from the prover behind a condition of its own either.

- Read the failing obligation: which refinement, at which call.
- Strengthen the precondition the caller can prove, split the function so each part states what it needs, or change the type so the bad case cannot be built.
- Where the prover cannot see through a library's test of a range, state the bound as a pattern, or as a helper refined to answer the comparison.
- Under strict overflow checking, prefer saturating arithmetic and splitting a text at a separator to index arithmetic in loop and string code: they pass with no refinement work and loosen nothing.
- Where the prover crashes or cannot read a construct, write it plainly: a loop, an insert, a hand-written implementation.
- A query past its timeout is split or re-stated, never given more time.

#### The toolchain

- The prover is the one installed on the machine, never one the tool builds itself. A missing or older prover is refused, naming the line that installs it, and is never a reason to skip the proof.
- The prover's flags are written once, the same for a run by hand as for the gate ([gate](help:gate)).
- A run of the prover ends, green or red, with each pure package's own verdict, one line each, or why it has none.

#### In Rust

The prover is Flux, and a pure crate opts in with `[package.metadata.flux]`: the gate requires `0 trusted; 0 ignored`.

- A refinement is a `#[flux_rs::sig]`, `spec`, `refined_by` or `invariant`, or the same written bare (`#[spec(…)]`) in a file that imports Flux's (`use flux_rs::attrs::*;`); `agent-cli doctor`'s `refinement` names a pure crate whose every one is the skeleton's.
- `str::len` has no Flux spec: bound a text by a type refined by its length (`#[flux_rs::refined_by(len: int)]`, an invariant on `len`, and a `usize[len]` field beside the text).
- What Flux cannot say, say with `proptest`.

##### A tool not on Flux yet

It needs four things, each as the skeleton writes it ("To read the skeleton" in `agent-cli new --help`): a pure crate with `[package.metadata.flux]`, `enabled = true` and `check-overflow = "strict"`; `flux-rs`, `flux-core` and `flux-alloc` among its dependencies, pinned as below; `verify.sh` at the root, which finds each such crate itself; and in `gate.sh`, `./verify.sh --gate` before the tests. `doctor`'s `flux` asks for the crate and `verify.sh`, and its `refinement` for a decision of the tool's own refined in the crate.

##### When a function does not verify

- Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, never hide code behind `cfg(not(flux))`, and never edit `gate.sh` or `verify.sh` to accept a non-zero count: `verify.sh --gate` refuses it, but for `#[cfg_attr(not(flux), derive(schemars::JsonSchema))]`, whose generated code unwraps a JSON literal Flux cannot prove and which the crate itself never calls.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic (a `-= 1` under `while x > 0` with a `?` in the body is refused).
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write a loop, `Map::insert`, a hand-written impl.

##### When the toolchain moves

`verify.sh` refuses a tree whose Flux pins are not the installed toolchain's, so each move of it asks every tool this, in order:

1. The pins: a tool `agent-cli new` made runs `agent-cli upgrade`. One made by hand runs `agent-cli doctor`: each `pin` finding's fix is the `rev` to write, of Flux's crates and of agent-help and agent-cli-runtime, all to be moved together: the libraries bring Flux at a revision of their own ([bump](help:bump), "What reaches a tool"), so moving Flux's alone leaves `Cargo.lock` two. Then `cargo update --workspace`.
2. The key of `[package.metadata.flux]` is `check-overflow`, in every Flux crate: Flux 6f28665 (flux-toolchain 2026.12.06) and later refuse the older `check_overflow`, in a library still pinned at a commit that spells it so too.
3. `verify.sh` and the gate's nightly: a tool whose `verify.sh` pins or builds a `fixpoint`, `z3` or `cargo-flux` of its own, or whose `gate.sh` writes a nightly in, takes the skeleton's `verify.sh` whole, its header with it, and `gate.sh`'s lines that set `RUSTUP_TOOLCHAIN` and run `./verify.sh --gate`. A tool made by hand reads both in a skeleton written in a scratch directory ("To read the skeleton" in `agent-cli new --help`).
4. `./verify.sh`, then adapt what the new Flux finds, as "When a function does not verify" says.

##### The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest: it brings its own `fixpoint` and `z3`, so pin and build none of them. Depend on the Flux crates at the revision the installed toolchain was built from, which `brew info sunfmin/tap/flux-toolchain` names: `agent-cli new` and `upgrade` pin it (this agent-cli's own, a finding, when no toolchain is installed).
- The verify script is `verify.sh`, and Flux's flags live in it. It reads the tap fresh and refuses a missing or older toolchain, naming the `brew` command that fixes it, and the Flux crates pinned at any revision but the one it was built from, naming both.
- To run Flux as a tool's gate does on code outside it (a minimal crate reproducing a crash), lay that code out as the tool is and run the tool's `verify.sh`, copied, from its root: a root `Cargo.toml` pinning `flux-rs`, `flux-core` and `flux-alloc` at the revision `brew info sunfmin/tap/flux-toolchain` names, the crate at `crates/<name>/Cargo.toml` (the only place `verify.sh` looks) with `[package.metadata.flux]`, `enabled = true` and `check-overflow = "strict"`, and `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`. It then runs with the gate's flags, toolchain and Flux, none of them copied by hand.
- The gate runs on the Rust nightly the installed toolchain names, so it moves when the toolchain moves, never on a date of the gate's own; a gate that sets its own is drift, `nightly`. `./verify.sh --toolchain` prints it and refuses one rustup lacks, naming the `rustup toolchain install` line that installs it, and `gate.sh` sets `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`, never a date.
- Each Flux crate's verdict is one line: `verify: crates/<name>-core: <n> checked; <n> trusted; <n> ignored`. Read those lines: Flux's summaries of the dependencies are not the crate's, and the script keeps them back.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.

### `agent-cli help output`

Every command prints exactly one JSON object on stdout, or a stream command one per line, the last its answer: that is the output contract.

- A failure is `{"error": "…"}` and a non-zero exit. Warnings go to stderr.
- An expected outcome is an answer with exit 0, not an error.
- An error names every fault at once, each with the line that fixes it.
- A stream command prints one `{"event": …}` per line before its answer, and its exit code is derived from that last line ([streams](help:streams)).
- Any exception to these is named in the top-level help.

#### Refusals

- Every refusal is an entry of one table in a pure package, its table of refusal codes: its code is the entry's name, its help is written on the entry, and it carries what its fix needs.
- The answer names the fix as a key, not inside prose: `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}`. `doctor` answers `findings`, each `{"finding", "fix"}`.
- A refused command changes nothing.
- Collect every fault before answering; stop early only where past a fault nothing more can be known (a broken byte stream).
- A command whose job is to fail a hook (a `check`) may exit non-zero on its finding: give it its own exit code, distinct from refusals, keep the refusal's shape, and name it in the top-level help. Exit codes are constants, placed in help by a placeholder.
- The exit code, and for a served command the HTTP status, is derived from the refusal in the pure package, never chosen where it is printed ([handle](help:handle)).

#### In Rust

- The table of refusal codes is one enum in a pure crate: a refusal's code is its variant's name, its help the variant's doc comment.

### `agent-cli help compose`

A command's answer may become another command's input: a command that takes one reads it as that answer's own type, versioned, and refuses what it does not know.

- It takes the answer as one JSON object, from a file argument, `-` for stdin, so `a | b -` composes them. Its type is the producing command's answer type itself, from that tool's pure package: never a second schema of the same answer.
- An answer meant to be read by another program (on another machine, by another version) names its kind, `<tool>.<answer>`, and its format's version, beside its fields: `{"kind": "…", "version": <n>, …}`. The version is raised whenever a field is renamed, removed or changes meaning.
- The reader refuses an unknown kind, an unknown version and an unknown field, each with its code and fix, and never ignores one: the specification is generous, its reading strict.
- A key that names a thing the next command takes as an argument is named as that argument: an answer's `id` feeds `--id`, not `entry_id`.
- The runtime's `input` is the one reader: it reads a type of the pure package that names its kind and version, refusing with the runtime's codes `bad_input`, `unknown_kind`, `unknown_version` and `unknown_field`, and the producer's answer holds that type stamped, printing its kind and version. The skeleton's `db` pattern composes `add` into `get -` so.
- A source that parses JSON from stdin other than through that reader is drift, `compose` ([alignment](help:alignment)). doctor reads its code, not its comments or string literals, and one file at a time: a read of stdin in one file passed to a parse in another goes unseen.

#### Another machine

A tool reaches no other machine itself: how bytes get to another machine is its caller's choice, not the tool's.

- A tool reads and writes the machine it runs on. Another machine is reached by its caller, through a pipe, `<tool> … | ssh <host> <tool> … -`, or through the tool's own `serve` and its HTTP transport ([serve](help:serve)).
- A tool never runs a remote shell or copy program: `ssh`, `scp`, `sftp`, `rsync` or the like. A tool whose job is to call a service's API over HTTP is not caught by this rule.
- A source that runs one of them is drift, `remote_shell` ([alignment](help:alignment)), named by its file and line; its tests drive what they like.

#### Flags

A flag's name means one thing in every tool, and a command does one job: an agent guesses what a flag does from its name, and each option doubles the cases to test.

- A new job is a new command, not a flag on an old one. A command takes at most 9 options of its own, its positional arguments, the global options it inherits and its field flags aside; past it, split the command.
- A command that writes a record takes a flag per field, each under the help library's heading of fields, made from the tool's one table of the record's fields: `provider add <name> --auth-url <URL> --port <PORT> …`. A field flag takes a value and sets that one field; it never chooses what the command does, so a switch, or a value that picks a mode (`--format`, `--mode`), is an option of its own wherever it is listed, and `check` counts every switch.
- What a tool can detect is no flag: it reads the terminal, the file or the store itself rather than ask.
- `-` names stdin where a file is taken; `--` ends the options, so an argument after it is never read as one.
- The shared flags mean the same everywhere, and a tool takes each from the help library, never declared by hand: `--dry-run`, which writes nothing and answers what the write would; `--db <PATH>`, global, the store, else `<NAME>_DB`, else the XDG data directory's; `--all`, every one, not only those the command answers without it. There is no `--json`: every answer is JSON already.
- The help library's `check` refuses a shared flag declared by hand and a command past the bound, naming the command and its count; a value-taking option under the heading of fields is not counted.

#### In Rust

- The reader's type derives `deny_unknown_fields`.
- The one reader is `agent_cli_runtime::input`, the runtime's `input` feature: `input::read::<T>(path)` reads `T`, a type of the pure crate that implements `input::Format` (its `KIND` and `VERSION`); the producer's `Answer` holds it as `input::Stamped<T>`, which prints its kind and version.
- The heading of fields is `agent_help::FIELDS` (`help_heading = agent_help::FIELDS`).
- The shared flags are agent-help's types, flattened in with `#[command(flatten)]`: `agent_help::DryRun`, `--dry-run`; `agent_help::Db`, `--db <PATH>`; `agent_help::All`, `--all`. The check is `agent_help::check`.

### `agent-cli help manual`

Help is the only manual, written with the help library, which assembles it from where each fact lives.

A tool whose help is not on the help library yet (a hand-written text of its own on a command, or a help string) is moved onto it first, in a commit of its own, before the change that touches its help: the library pinned to a commit, and every existing command's and refusal code's text moved where its fact lives.

#### Where it lives

- Help is Markdown, written on the type that is each fact's one home: a subcommand's declaration, a refusal code's entry in its table, a topic's type. It is assembled when the tool is built; nothing is copied by hand.
- The types list the facts: the command tree and a table's entries, never a collection made at link time. A fact left out is a failure, never a silent gap: an entry without help does not compile, a command without text fails `check`.
- A test refuses a malformed command tree (a clashing flag, a duplicate name), which the argument parser otherwise refuses only when a run reaches it.
- The answer is the Markdown as written: no rendering, no wrapping, no width. Write each paragraph on one line.

#### What it answers

- `--help` answers the index: the tool's own text, then each command's line under its group, then each topic's line. `<command> --help` answers that command whole, `help <topic>` that topic, `help all` the whole manual; `-h` answers what `--help` does. What belongs to no command (how to sign in, the errors' shape, a concept every command shares) is a topic.
- A command's line in the index is the first line of its text; a topic's, the first sentence of its Markdown, so a topic opens with one. The tool's own text sends the reader to `<command> --help` before a command's first run.
- The manual says: what it is, what it needs, what to run first, the commands grouped by who runs them, the rules to know first, and every departure from the output contract.
- A command's help says: when to run it, what it reads and writes, what it answers (every key, with an example object), what it may refuse, what trips you up. Who runs it is its group, declared where it is defined.
- A command's or topic's help is written as a page of its own: its sections are `##` headings, the title left to the manual, which nests them under wherever it places that help.

#### What it never does

- A number, an exit code or a code list is written once, in code, and placed in help by a placeholder. A message names a topic by its topic reference, never by its name written out.
- The help library leaves a placeholder inside a constant's value as written: substitute it yourself, and a test asserts no help text holds `{const:`.
- Help names nothing its reader cannot open: no ADR numbers, no repository paths, no internal documents. The reader has the binary and its help, nothing else.

#### Shipping it

- Every tool ships `skills/<tool>/SKILL.md`: a description of when to use it and a few lines that send the agent to `--help`, the index, nothing more.
- The help library's `check` is the one test that keeps the manual whole: every command has text and a group, every placeholder and topic link names something, every topic opens with a sentence, none is named `all`, no shared flag is declared by hand, and no command takes more than 9 options of its own, its field flags aside ([compose](help:compose)).
- When a command changes, its help changes in the same commit.
- Test it as a stranger: from `--help` and the command's `--help` alone, could an agent that never saw the tool run it?

The whole `skills/<tool>/SKILL.md`, with `<tool>` the tool's name and the description the tool's own:

```markdown
---
name: <tool>
description: <--when>
---

# <tool>

Run `<tool> --help` first: it is the manual, and its only copy. Run `<tool> <command> --help` before a command's first run, and `<tool> doctor` first on a new host.
```

#### In Rust

- The help library is [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help), from git, pinned to a commit ([bump](help:bump)). A help of a tool's own is a hand-written `about`, `long_about`, `after_help` or help string.
- A tool wires it as below; nothing else in agent-help needs reading for this. A topic is an empty struct deriving `Topic`, its name kebab-case and never `all`, its Markdown its doc comment, or a file of its own under `src/help/` by `#[doc = include_str!("help/<name>.md")]`. The Markdown opens with the sentence the index shows, its sections `##` headings and no title of its own, which the manual writes. `agent_help::binary!` names the binary once, at the root of the crate that derives topics: a crate deriving one without it fails to compile, not finding `__AGENT_HELP_BINARY`. A message names a topic by `<Topic>::REFERENCE`, which prints `<binary> help <name>`. A table is an enum deriving `agent_help::Help`, each variant's doc comment its entry, placed in a command's text by a placeholder, in braces, of `table:` and the name `.table()` gives it; a constant, of `const:` and its name.

  ```rust
  use agent_help::{Help, Topic};

  agent_help::binary!("<tool>");

  /// Run `<tool> login` once; it keeps the token in the keychain.
  #[derive(Topic)]
  #[topic(name = "sign-in")]
  struct SignIn;

  /// Why `<tool>` refused a request.
  #[derive(agent_help::Help)]
  enum Refusal {
      /// The name is taken by another plan.
      NameTaken,
  }

  /// The most plans a store keeps.
  const MAX_PLANS: u32 = 10;

  /// `cli` is clap's tree, `Cli::command()`.
  fn help(cli: clap::Command) -> Help {
      Help::new(cli)
          .topic::<SignIn>()
          .table::<Refusal>("refusal")
          .constant("MAX_PLANS", MAX_PLANS)
  }

  fn main() {
      assert_eq!(SignIn::REFERENCE.to_string(), "<tool> help sign-in");
      let _ = help(clap::Command::new("<tool>"));
  }
  ```

  The tool parses with `help(Cli::command()).clap()`, clap's tree whose every `--help` and `-h` answers from the manual, and which is an error, before any run, when the manual is broken. Its `help <topic>` command prints `.topic_help(topic)`, which answers `all` with the whole manual, and a bare `help` prints `.index()`. Each is a `Result` whose error says what to fix.
- Help is written as doc comments: on a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. The command tree is clap's, and a table's entries are its enum's variants: a variant without help does not compile.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree, which clap otherwise panics on only when a run reaches it.
- A constant's value is given with `.constant()`, and the check is `agent_help::check`.
- `skills/<tool>/SKILL.md` is written by hand, from the file shown above, which `agent-cli new` writes: no test or command generates it. agent-cli's own skill, its whole manual, is the exception, made for an agent without the tool installed: do not copy how it is made.

### `agent-cli help state`

The process holds nothing: the truth lives in the world (files, other CLIs, the tool's own database), and each request reads it again, never from memory.

- No daemon state, no cache that is the truth, no file only this tool understands. The one exception is the tool's own database, its schema declared in code and exported as JSON by a command ([database](help:database)).
- Every write is idempotent: run twice, same world.
- Kill it anywhere and the next run finishes the job from what it reads.

#### Writes

- A write is whole: to a temp file beside the target, flushed, renamed over it, so a kill leaves the old file or the new. A write to the tool's own database is one transaction instead.
- Writes that may run at once take an exclusive lock on a file of its own (the rename replaces the target's inode); a read needs none. Without a lock, the help says to run one at a time.
- Writing what is already there changes nothing, version included, and answers `"changed": false`.
- A write to the tool's own store that changed something appends its changes in its transaction, and a read answers the store's cursor, so a caller follows on from it with `changes --since` ([database](help:database)).
- A write answers `changed` and takes `--dry-run`, which answers what the write would and writes nothing. It decides from its arguments alone, reading no credential or environment, so it runs and is tested without them; a write to the tool's own database decides from the store too ([database](help:database)). A tool that only reads needs no dry run.
- A write that changed something answers `undo` beside `changed`: the command lines, in order, that put the world back as it was, built in the pure package from what the write decided. A write that changed nothing answers no `undo`, and `--dry-run` answers the `undo` the write would. Each line is itself a write of the tool, under these same rules: idempotent, with `--dry-run`, answering its own `undo`. An agent that may not ask acts on a write it can take back ([beliefs](help:beliefs)); to make a delete undoable, keep what it deletes.
- An `undo` line never carries a secret value: a command line lands in argv and in its caller's logs. A write whose undo would restore one keeps what it replaces or deletes sealed, never in plaintext, and its line names that copy without its value (`<tool> restore <ref>`); a write that keeps no sealed copy is irreversible, as below. A line that reads the value on stdin is no undo: whoever runs it holds no copy to give.
- A write that cannot be undone (it sent something out, it deleted what it holds no copy of) says so in its help, and answers `"undo": null` with `irreversible` saying why; its `--dry-run` answers the same, so the caller knows before it runs. The runtime's `job cancel` and `job resume` answer the same field.

#### In Rust

- With agent-cli-runtime the field `undo`, or `"undo": null` with `irreversible`, is its `Undo`.

### `agent-cli help handle`

A command is data: the parser turns it into a `Request`, one function `handle` answers it with an `Answer`, and the CLI only carries them.

- `Request` and `Answer` are types of a pure package, each read and written as JSON. The `Answer` is the JSON the command prints ([output](help:output)); a refusal is an `Answer` too.
- Every command runs through one function, `handle(Request) -> Answer`, in an effect library package: the package that reads the world, asks the pure packages, and acts.
- The binary is: parse, `Request`, a transport, `Answer`, print, exit code. The transport is in-process (a call to `handle`) or HTTP to a server's `handle` ([serve](help:serve)); nothing else differs.
- The HTTP API's bodies are `Request` and `Answer` themselves: there is no second schema of the API to keep in step.
- The exit code and the HTTP status are both derived from the refusal, in the pure package that holds the refusal codes, so a local run and a remote call answer the same: same JSON, same exit code.

#### Their JSON

The skeleton's core package gives each the JSON shape below; a new command keeps it, and a template written by hand copies it.

- A `Request` is tagged: the command's name, in snake case, under `command`, and its fields beside it. `doctor` is `{"command": "doctor"}`; `add` is `{"command": "add", "text": "…", "id": null, "dry_run": false}`.
- A command with verbs holds a type of its own, tagged `verb`, its verb's name in snake case: both tags in one object, `{"command": "session", "verb": "refresh", "refresh": "<token>"}`. The tag is `verb` whatever the tool calls its verbs.
- A command with verbs and fields common to every verb keeps those fields once, beside its verbs, still one object: `{"command": "store", "verb": "push", "dry_run": false, "dir": null}`, never the verb an object of its own nested under a field's name.
- An `Answer` is untagged: each kind prints its fields alone, `{"findings": […]}` for `doctor`, with no tag naming it. JSON read back is the first kind whose fields fit it, so a kind whose JSON another would also read goes ahead of that other.
- A refusal is `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}` ([output](help:output)), each `code` a refusal's name in snake case, `"usage"`.

#### Which machine it reads

- `handle` reads only the machine it runs on. Run locally, that is the caller's; served, the server's.
- A command that needs the caller's machine (its files, its CLIs, its environment) has the client read it and put what it read in the `Request`, as the effect package passes what it read to a pure package. `handle` then decides from the `Request`, wherever it runs.
- Each command's help says which side it reads: the caller's machine, through the `Request`, or the machine `handle` runs on.

#### In Rust

clap parses the command into the `Request`; `Request` and `Answer` are serde types in a pure crate, and `handle` is in the effect library crate. A tool that keeps them otherwise is drift, `handle` ([alignment](help:alignment)). The skeleton's core crate gives each this serde shape:

- `Request` is `#[serde(tag = "command", rename_all = "snake_case")]`.
- A command with verbs holds an enum of its own as one variant, `Session(SessionCommand)`, that enum tagged `#[serde(tag = "verb", rename_all = "snake_case")]`.
- A command with verbs and fields common to every verb keeps those fields once, beside its verb enum, the enum under `#[serde(flatten)]`: `Store { #[serde(flatten)] verb: StoreVerb, dir: Option<String> }`, `StoreVerb` tagged `verb` as above, is still one object, `{"command": "store", "verb": "push", "dry_run": false, "dir": null}`. Without `flatten` the verb is an object of its own, nested under its field's name. Flux checks a core crate with `flatten` in it as without: the template's `Purge` flattens its `Confirm` in.
- `Answer` is `#[serde(untagged)]`: JSON read back is the first variant whose fields fit it.
- A refusal is the variant `Refused`, each `code` a `Refusal`, `#[serde(rename_all = "snake_case")]`: the variant's name in snake case.

### `agent-cli help capabilities`

Every tool has the core; a database, a server, jobs, streams, sessions, operators and support are capabilities it chooses, and a tool that does not need one does not take it.

- **The core**, in every tool: the pure packages, `handle` ([handle](help:handle)), the help, the gate, the fits (slimfit, truefit, docfit), the release.
- **The capabilities**: `db` ([database](help:database)), `postgres`, the same store on Postgres for many servers sharing one database ([database](help:database)), `serve` ([serve](help:serve)), `jobs` ([jobs](help:jobs)), `stream` ([streams](help:streams)), `session` ([sessions](help:sessions)), `operators` ([operators](help:operators)), `support` ([support](help:support)). A tool has one store, `db` or `postgres`, never both: the generator's `new` and `add` refuse the second, `two_stores`. `jobs` needs a store, and brings `db` when the tool has neither; `session` and `operators` need a store and `serve`, and each brings `serve`, and `db` when the tool has neither store; `support` needs a store, `serve`, `session` and `operators`, and brings each.
- They are chosen at the generator's `new --with <capability>,…` and one is added later with its `add <capability>` ([alignment](help:alignment)). The tool records its choice, and the version of the skeleton it was made from, in its tool file, the generator's, at its root.
- The rules of the database, the builds, HTTP and listening hold only for a tool with a store or `serve`; a core tool has none of them.

#### The runtime

- What every tool would otherwise write again (opening and migrating the database, the HTTP transport and server, the job runner, the NDJSON stream) is one library, the runtime, with a part for each capability, `db`, `serve`, `jobs`, `stream`, `session`, `operators`, `support`, and `postgres`, the store on Postgres in place of `db`'s SQLite.
- A tool takes it at one version, as it takes the help library, with only the parts it chose. An upgrade of the runtime is a move to a newer version.
- A client build, which has no store, takes of each part only the command and its answers. Each store keeps its changes ([database](help:database)), and `stream` comes with `jobs`, for `job follow`, and with each store, for `changes --follow`. The runtime also reads another command's answer, `input` ([compose](help:compose)), and starts the throwaway Postgres cluster of a test, `cluster`. What it decides is in a pure package of its own, which the prover checks. Its refusals are one table, which the tool's help registers beside its own.
- A tool's repository holds only its own code: its `Request` and `Answer`, its `handle`, its list of migrations, its commands. Never the runtime edited: code edited in each tool cannot be brought back to one home.

#### Not built yet

The generator's `new` writes each capability `--with` names wired to the runtime around a pattern, not the tool's own code: each is a finding of its answer, naming the topic to follow as it replaces the pattern. Its README and its skill are seeds, written for the tool to fill in.

#### In Rust

The generator is agent-cli: its `new`, `add`, `upgrade`, `doctor` and `next` are `agent-cli new`, `agent-cli add` and so on, and the tool file is `agent-cli.toml`. The runtime is `agent-cli-runtime`, in the agent-cli repository, a tool's dependency from git pinned to a commit, as agent-help is, never a copy: an upgrade of it is a bump of that commit. Its parts are cargo features of the same names.

- Its `db`, `serve`, `jobs` and `stream` are built, and `job-command`, the `job` command and its answers alone, for a client build, which has no store: `agent_cli_runtime::db::Store` opens, migrates and exports the store; `serve::Server` serves `handle`, `serve::call` is the client, `serve::Api` lists the paths for `help api` and derives `help openapi`; `jobs::Jobs` queues, waits for, cancels, resumes, runs and follows jobs, and `jobs::JobCommand` is the `job` command; `stream::Events` is a stream's event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it. The runtime's `jobs` feature brings `stream`, for `job follow`, and its `db` and `postgres` bring it for `changes --follow`.
- Each store keeps its changes: `changes::Log` appends a write's changes in its transaction and reads the store's cursor, `changes::Changes` answers the `changes` command, and `changes-command` builds `changes::ChangesCommand` and its answers alone, for a client build.
- Its `postgres` feature is `pg::Store`, which opens, migrates and exports the store on Postgres, for a tool many servers run against one database ([database](help:database)), and its `cluster` feature, `cluster::Cluster`, the throwaway cluster a tool with `postgres`, or one testing against Postgres without it, starts for each of its tests, by the `tests/postgres.sh` agent-cli keeps in it.
- Its `session` feature is `session::Sessions`, which issues, refreshes and revokes a user's sessions in the store, `session::SessionCommand`, the `session` command, and `session::Bearer`, the authenticator that verifies an access token ([sessions](help:sessions)); `session-command` builds the command and its answers alone, for a client build.
- Its `operators` feature is `operator::Operators`, which issues and revokes operators' credentials, checks each command against the role it declares, plans an irreversible one before it runs, masks the personal fields of every answer and appends every write and every reveal to the audit, `operator::Guard`, the authenticator that verifies a credential, and `operator::OperatorCommand`, the `operator` command ([operators](help:operators)); `operator-command` builds the command, its answers and the client's `operator::headers` alone, for a client build.
- Its `support` feature is `support::Support`, which keeps users' feedback as tickets and their inbox, answers the `support` command, and calls the tool's `support::Push` inside a reply's transaction ([support](help:support)); `support-command` builds `support::SupportCommand` and its answers alone, for a client build.
- Its `input` feature is `input::read`, the one reader of another command's answer ([compose](help:compose)), which the skeleton takes with `db`.
- What it decides is in `agent-cli-runtime-pure`, which Flux checks. Its refusals are one table, `agent_cli_runtime::Refusal`.

##### The libraries' API

Each topic's Rust part names the types and calls its capability takes. The rest, each signature and what it refuses, is in the doc comments of the libraries' sources, which cargo holds at the commit the tool pins; a checkout of agent-cli may be at another. In the tool's repository, this prints where they are:

```sh
cargo metadata --format-version 1 | jq -r '.packages[] | select(.name | test("^agent-(help|cli-runtime)")) | .manifest_path'
```

Beside each `Cargo.toml`, `src/lib.rs` opens with the crate's parts, one module each. agent-cli-runtime's `Cargo.toml` says what each feature brings, and its `tests/bin/notes.rs` is a tool wired to it; agent-help's `examples/plans.rs` is one wired to agent-help.

### `agent-cli help database`

A tool with `db` keeps its own data in one SQLite database that belongs to `handle`, not to a server, so a local run and a served one read and write the same way.

A tool chooses one store when it is built: `db`, SQLite, for a tool whose data lives on the machine it runs on, a CLI's; `postgres`, below, for a tool that runs as many `serve` processes, on one machine or more, reading and writing the same data at once. Its migration steps are written in one SQL dialect, so a tool has one store, never both.

- SQLite built into the tool, at the one version the runtime pins; the journal in WAL mode.
- A write is one transaction: the database's data is never written by temp file and rename ([state](help:state)), and a kill leaves the transaction whole or not begun.
- A write that reads first takes the write lock first: its transaction is immediate. A deferred one reads under a shared lock, and when another write commits before it writes, SQLite refuses it `database is locked` at once, whatever the busy timeout, since what it read is stale. Served, writes come at once from many requests; the skeleton's `add` takes the lock first, its dry run, which writes nothing, does not.
- The default path is in the XDG data directory, `$XDG_DATA_HOME/<name>/<name>.db` (`~/.local/share` when unset); `--db <path>` or the environment variable `<NAME>_DB` overrides it.
- `handle` reads it again on each request, holding nothing between them.
- A write's `--dry-run` ([state](help:state)) runs the write's own transaction, its reads and its decision, and neither writes nor commits: it answers as the write would, `not_found`, `changed` or the id a new row would get, from what the store holds. It opens the store as every command does, migrating it, and reads nothing else: no credential, no network, no environment but what finds the store. The skeleton's `add` is one, its test holding that the store has no row of it after.

#### Migrations

- Opening the database migrates it, idempotently. Its version is SQLite's `user_version`; the steps are an ordered list in a pure package, step `n` taking the store from version `n - 1` to `n`, each step and its `user_version` written in one transaction. Processes and threads that open it at once, a store not yet made included, each wait their turn, so it is made and migrated once and nothing opens it first to warm it.
- A store at a version newer than the binary knows is refused: `store_newer`, its fix to upgrade the tool. It is never written by an older binary.
- Steps are only appended: a released step is never edited, since stores already past it will not run it again.

#### Changes

A store keeps what its writes changed, and anyone reads it from a cursor on: a caller that must notice a change, an agent waiting for one or a GUI showing it at once, follows the changes instead of reading the whole store again and again.

- A write that changed something (`"changed": true`) appends, in its own transaction, one row per thing it changed to the runtime's table `changes`: `{cursor, at, kind, id, from, to}`, `kind` the tool's name for the thing (`entry`), `id` its id as text, `from` and `to` its JSON before and after, `null` for one created or deleted, its personal fields masked as answers mask them ([operators](help:operators)). A write that changed nothing (`"changed": false`) and a `--dry-run` append nothing, and a reader never sees a change whose write did not commit. A write that commits without appending is drift the generator's `doctor` names, `changes` ([alignment](help:alignment)).
- The cursor is opaque: a string the tool hands out and takes back, which a caller never compares or parses. On the table `changes` it is the row's `seq`, which only grows, as text.
- A read answers the store's cursor beside its data, read in the same transaction (on Postgres the read's transaction is `REPEATABLE READ`, one snapshot for both): the skeleton's `get` and `db export` do. A caller reads once whole, then `changes --since` that cursor, missing no change and seeing none twice.
- `<name> changes [--since <cursor>] [--kind <kind>] [--limit N]` answers `{"changes": […], "cursor"}`: the changes after the cursor, oldest first, at most 100 unless `--limit` says, and the cursor to pass next; with no `--since`, every change kept. With `--follow` it is a stream ([streams](help:streams)): one event per change as its write commits, read every 20 ms as `job follow` reads, no daemon; its reader ends it, `closed` at the next change it cannot print. Served, `/changes` is a stream path of `help api`. Every tool with a store has it, answered by the runtime, whose stores bring `stream` for it: one that mounts none is drift the generator's `doctor` names, `changes`, its fix to mount it, then append in each write, as one task ([alignment](help:alignment)).
- Changes are kept 7 days, unless the store's config says otherwise (`changes.retention_days` of `runtime_config`). A write prunes those older as it appends; no daemon does. A `--since` older than what is kept is refused `cursor_expired`, its fix to read the store whole again and take that read's cursor.
- On Postgres, sequence values commit out of order: a reader past seq N+1 would skip an N that commits after it read. So an append first takes the table's lock, `LOCK TABLE changes IN EXCLUSIVE MODE`, held to its commit, and changes commit in the order of their seqs; readers do not wait for it. On SQLite the one writer orders them.
- A tool whose store is an append-only log keeps no table `changes`: its log is its changes, each event one change, `{cursor, at, kind, id, event, data}`, the event's type and data in place of `from` and `to`, its cursor the log's position. A log never pruned never answers `cursor_expired`. Every change has `cursor`, `at`, `kind` and `id`.
- A tool whose store is its own, not the runtime's (an event log on a driver), is not asked for `changes`: its log is its history. One that mounts a `changes` command of its own all the same, taking `--since`, `--kind`, `--limit` and `--follow` and answering as above, keeps it whole: each of its writes records its change in the transaction it commits; on a log, writing the event is that record. A write that records its change some other way the doctor cannot read is a departure from `changes`, its decision record saying how ([alignment](help:alignment)).
- Only the store's changes are recorded: files and other CLIs are the world, not the tool's ([state](help:state)). The runtime's own tables, of jobs, sessions, operators and support, append none: a job has `job follow`, and an operator's write its row of the audit.

#### The runtime's tables

A store holds the runtime's tables beside the tool's: `runtime_config`, `changes`, and with `jobs`, `session`, `operators` or `support` that feature's tables; on Postgres `store_version` too. The store answers which tables are the tool's own, which the runtime's, and which a wipe empties, derived from the runtime's migration steps, so a tool never names a table of the runtime's by hand nor lists the schema itself.

A tool's "delete all the user's data" (a wipe) does, with each:

- Its own tables, as the store answers them: deletes their rows.
- `changes`: deletes its rows, since its `from` and `to` hold the user's data. Its cursor still only grows, so a follower's cursor stays valid.
- `runtime_config`, and Postgres's `store_version`: never touches them. They hold the store's versions, not the user's data; a store with them deleted would migrate its tables again over the ones it holds. The runtime refuses a delete of their rows, or a truncate on Postgres: `runtime_config is the runtime's: a tool never deletes its rows`, failing the whole wipe's transaction.
- The tables of jobs, sessions, operators and support: leaves them to their own commands ([jobs](help:jobs), [sessions](help:sessions), [operators](help:operators), [support](help:support)).

#### Export

The schema is declared in code, and a `db` command answers the whole store as JSON (`<name> db export`), so the database is never a file only this tool understands.

#### Postgres

The runtime's `postgres` is the same store on Postgres, each rule above held the Postgres way.

- `--db <URL>`, the shared flag for a URL in place of the one for a path, or `<NAME>_DB` is its connection string (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`). It has no default: with neither, `no_store_url`.
- Opening it migrates it with the tool's same ordered steps. Its version is the one row of the table `store_version`; each step and its version are one transaction that first takes a transaction-scoped advisory lock (`pg_advisory_xact_lock`) and reads the version again, so servers that open it at once wait their turn and it is migrated once. A store newer than the binary is refused, `store_newer`.
- A write is one transaction: a kill or a lost connection rolls it back, so it is whole or not begun.
- A write that reads first locks what it decides from before it reads, under Postgres's default isolation, read committed: `SELECT … FOR UPDATE` for rows that exist, `LOCK TABLE <table> IN SHARE ROW EXCLUSIVE MODE` when it decides from rows that may not (the next number, a name not yet taken). Without it, two servers decide from the same read and both write.
- A write's `--dry-run` runs the write's own transaction and rolls it back.
- With `jobs`, the job tables are migrated after the tool's steps, their version kept in `runtime_config` as SQLite's are, and the runtime's jobs run there.
- `<name> db export` answers the same JSON as SQLite's, the tables of its schema but `store_version`: an integer or a float a number, a boolean a boolean, `bytea` lowercase hex, any other type its text.
- Its tests run on a throwaway cluster of their own: a temp dir holding a copy (a clone where the filesystem has them) of a data directory `initdb` made once per host and Postgres version in the user's cache, `pg_ctl` starting it on a unix socket there, stopped and removed when the test ends. No container, no account, no server shared between tests. The Postgres script, the skeleton's, which the generator's `new --with postgres` writes, and `upgrade` writes for a tool whose manifest takes the runtime's `cluster` without `postgres` (its tests run on a database of another's), names the Postgres they run, refusing a host without it with the line that installs it, and starts and stops a cluster, first removing this user's System V shared-memory segments a killed postmaster left (none attached, its creator dead), so killed runs never use up the host's; the runtime's `cluster` is one, for a test. The skeleton's tests start one each, and its gate one more for its server.
- How many of those tests run at once is capped by a test group of the test runner's, in a file `new`, `add postgres` and `upgrade` write and `doctor` finds missing: each cluster takes one System V shared-memory segment, a macOS host has 32 in all (`kern.sysv.shmmni`), and the test runner otherwise runs as many tests as the host has cores, so two runs side by side fail with `could not create shared memory segment: No space left on device`. A test of the tool's own that starts a cluster belongs under the group's filter; the file says the cap and how it was measured.

#### In Rust

- SQLite is `rusqlite`, its `bundled` feature. An immediate transaction is `TransactionBehavior::Immediate`.
- A write appends its changes with `changes::Edit::of::<T>(kind, id, from, to)`, masked by the marks of `T`, then `transaction.append(&[edit])` (`changes::Log`, on either driver's transaction). A read takes the cursor with `Log::cursor`, the retention is `Log::retain`, and `changes::Changes` answers `changes`, `Changes::new(name, db, STEPS)?.answer(command, events)`, or `Changes::postgres` with the same arguments; the runtime's `db` and `postgres` features bring `stream` for `--follow`.
- A store of the tool's own mounts its `changes` as a variant `Changes` of its clap command enum (`#[derive(Subcommand)]`), `Changes { since, kind, limit, follow }`: `agent-cli doctor` reads that variant as mounted, as it reads `ChangesCommand` or `Changes::answer`, and the tool as having a store, so it reads each write: a function that commits a transaction (`.commit()?`) calls `.append(` in it, itself or through a function of its crate, as a log's append of its event does.
- The tool's own tables are `Store::tables()`, the runtime's `Store::runtime_tables()`, and those a wipe empties, the tool's own and `changes`, `Store::wiped_tables()`, on either driver: a wipe deletes the rows of the last. A wipe appends no change: it empties `changes` too, and an append would write the user's data back into it; `doctor` reads a function that takes `wiped_tables()` and deletes rows as a wipe, no write lacking an append.
- On Postgres, the store is `pg::Store`, its client the synchronous `postgres` crate, as the rest of the runtime is: a tool has no async runtime of its own. Its `--db <URL>` is the shared flag `agent_help::DbUrl` in place of `agent_help::Db`. A write's transaction is `store.client().transaction()`. Its jobs run with `jobs::Jobs::postgres`, and a test's cluster is `cluster::Cluster`: `Cluster::start(script, name)`, `script` the path of `tests/postgres.sh` and `name` the test's own, of any length, kept in the file `name` of the cluster's directory, `url()` its connection string, `stop()` to stop it midway; dropped, it is stopped and removed, and a start first removes those whose process was killed.
- The Postgres script is `tests/postgres.sh`.
- The test group is nextest's, in `.config/nextest.toml`.

### `agent-cli help serve`

A tool with `serve` builds as one, two or three binaries of one name: local, server and client, each built from its one binary package.

#### Builds

- `local`, the default: `handle` and the database in the process.
- `serve`: adds `<name> serve`; needs `local`, since it serves the `handle` in the process.
- `remote`: an HTTP client to a server's `handle`, chosen by `--server <url>` or the environment variable `<NAME>_SERVER`.
- The builds: all-in-one, `local,serve,remote`; a server, `serve`; a client, `remote` alone, which has no database driver and no `handle` package in it.
- Each build's binary has the tool's one name.

#### HTTP

- HTTP/1.1 and JSON. Each command has one path, derived from the command tree: `POST /<command>/<subcommand>`. The request body is the `Request`, the response body the `Answer`, and the status is derived from the refusal as the exit code is ([handle](help:handle)).
- The body is the tool's whole `Request` as JSON, not the subcommand's arguments alone. The skeleton's `Request` is tagged `"command"` and a group's command (`session`, `job`) `"verb"`, both snake_case, each argument a field of its own name, as the session commands' bodies show ([sessions](help:sessions)). A `--dry-run` left out is false. A client in another language writes that JSON; `help openapi` gives each body's schema.
- The path routes and authenticates; the body alone says which command `handle` runs, and nothing checks one against the other. An unknown path is refused `unknown_path` (404), a body that is not a `Request` `bad_request` (400). A caller of an open path is anyone whatever its body names, so `handle` decides from the caller's identity, never from the path it was sent to; the call carries the path.
- `<name> help api`, made from the same help, lists every path with its command's line. `<name> help openapi` answers the same paths as an OpenAPI 3.1 document, for a client generator: its schemas are derived from the `Request` and `Answer` types of the tool's pure package, each operation takes its command's part of the `Request` (the variant its path names by its tags, `command` and `verb`, as a schema of its own; the whole `Request` where none is found) and answers the `Answer`, and a status from 400 up answers the refused shape, its fault codes the runtime's and the tool's. A guarded server's document declares each credential it takes, among its `securitySchemes`, `operator` (the header `X-Operator-Token`) and `bearer` (`Authorization: Bearer`); gives every operation but an open path's `security`, any one of them; and, with operators, names in each operation's `description` and `x-role` the least role its command needs. Both are derived, from the command tree and the types, each time they are asked for: the OpenAPI document is not a second home of the API, and nothing keeps it by hand.

#### Pages

A tool that also serves pages to a browser serves them on the same server and address as its commands, with no listener or HTTP code of its own: it gives the server a page handler, which answers every request that is not a command's `POST`, a health check or a stream, a page's `GET` or `HEAD`, a form's `POST`.

- The handler takes the call, as `handle` does, and the request: its method, target (its path and query), path, headers and body. It answers a status, headers and a body; the server adds the body's length and `X-Request-Id`, and answers a `HEAD` the head alone.
- A page is authenticated as a command is, an open path matched without its query, and a refused caller is answered the refusal as JSON. It is logged, and drained on SIGTERM, as a command is.
- One kept-alive connection carries pages and commands in any order. Which pages there are, and how much of a body a page reads, are the tool's; a request no page answers is answered as the tool says, such as 404.
- Pages are no part of the API: `help api` and `help openapi` list the commands alone.

#### A tool made by hand

A tool the generator's `new` did not make (its `add serve` answers `no_skeleton`) wires `serve` into its binary package by hand, as the skeleton's binary does: the builds above, none of them without a transport; a `Request` and `Answer` read and written as JSON, with their schema for `help openapi`, the `Answer` deciding its exit code and HTTP status and answering a call refused before `handle`; the `Request` a type of its own, never the parser's; the API, made from the command tree, naming the commands the binary answers itself, never served (`help`, `serve`, with jobs `job/run`, or a command of the tool's own such as `db/import`); the client, which calls `handle` in the process when there is no `--server`; the server; and `help api` and `help openapi` answered from the API.

#### Files

- A command that takes a file, such as a photo, has a file parameter, the runtime's, which `serve` brings. Its `Request` holds the file the binary reads from it: the bytes, the file's name and its content type, which `handle` takes the same however the command came.
- Locally it is a path, `--photo <path>`. Over HTTP the body is `multipart/form-data`: the part `request` is the `Request` as JSON, in which the file is the name of its part, and the part `photo`, named as the parameter is, holds the file, its `filename` and `Content-Type` the file's. The runtime's client sends it so; `help openapi` describes the command so.
- A file parameter given several times, `--screenshot a.png --screenshot b.png`, is a list: a part of its name for each file, in order. The tool's API says how many it takes; a server refuses one more `bad_request`, and `help openapi` describes the part as an array. Each time it may be given adds a whole file's limit to the body's bound: 1000 times with files of 256 MiB lets a body be 1000 × 256 MiB.
- A server bounds a body: 1 MiB for the `Request`'s JSON, and for its files the least of each part's limit summed, a part once for each time it may be given, and the tool's bound of them together, none unless its API says. A body whose files pass that bound is refused `too_large` (413), as soon as the server has read past it, or before a byte when the body's length says so; `help openapi` gives the bound in the body's description. Locally each file is read alone, against its own limit.
- The tool declares how large a file may be once, a constant of its core: the binary reads with it, and its API takes it, 1 MiB unless it says. A larger file is refused `too_large` (413): locally before it is read, served as soon as the server has read past the limit, or before a byte when the body's length says so. The `Request`'s JSON is at most 1 MiB.
- A stream or a job takes no file: a stream's input is its upload, and a job's request is kept in its store.

#### Listening

- `serve` listens on `127.0.0.1` by default, without auth: it refuses any other address (`not_loopback`).
- A tool serves another machine only with an authenticator, and only once its own decision record decides its auth: how a caller logs in, and how its credential is issued and kept. No tool serves another machine without one.

#### Auth

- The tool's core defines its caller's identity, a type of its own (such as `Anyone`, `Operator`, `User(id)`), and `handle` takes it beside the `Request`: `handle(&caller, request)`. Whether a caller may do a command is `handle`'s to answer, from it.
- Its effect package implements the runtime's authenticator: it reads the request's headers (the bearer token of `Authorization: Bearer <token>`) and answers the identity or a refusal, `no_credential`, `bad_credential` or `credential_expired` (401), or `forbidden` (403); the status derives from the refusal, as every refusal's does. It lists the paths of the commands any caller may call, such as a health check and the login itself: they are never authenticated, and `handle` takes anyone.
- A guarded server listens on any address, `0.0.0.0` too, and answers each request with `handle` and its call: the caller's identity, the client's address, and the request's id; a refused caller is answered its refusal, and `handle` is not called.
- A command run in the process, with no HTTP, has no request to authenticate: the tool passes `handle` the identity its help names for a local run, such as the machine's operator.
- A tool whose users log in takes `session`: its login issues sessions, and the runtime's bearer authenticator is its authenticator, ready made ([sessions](help:sessions)).
- A tool run by a back office takes `operators`: each operator's credential and role, the runtime's guard its authenticator, ready made, an audit of every write, and a plan before every irreversible command ([operators](help:operators)).
- The client sends its credential as a header beside its call: `Authorization: Bearer <token>`.

#### Behind a load balancer

A tool scaled out runs as many `serve` processes behind a load balancer, each stateless, its data in the Postgres store ([database](help:database)).

- HTTPS ends at the load balancer: `serve` speaks plain HTTP and has no TLS. It listens where only the load balancer reaches it.
- The client's address: the server names the trusted proxies, each an address or a network (`10.0.0.0/8`), a flag or setting of the tool's own; a name that is neither is refused `bad_proxy`. A request from one has its client read from `X-Forwarded-For`, from the right, the first address no trusted proxy added; from any other address the header is ignored, and the client is the peer. `handle` takes it in its call, for a quota or a fraud check.
- Health checks, never authenticated and in no API listing: `GET /healthz` answers 200 `{"live": true}` while the process serves; `GET /readyz` answers 200 `{"ready": true}` while the server is not draining and the tool's readiness probe answers that it is ready, such as while its store opens, else `not_ready` (503).
- Draining: sent SIGTERM, the server takes no new connection, answers `/readyz` `not_ready`, and returns once every request it is answering is answered, or after its bound, 20 s unless the tool says, under the 30 s a container is given to stop; the binary then exits 0. A rolling release cuts no request.
- The request's id: its `X-Request-Id` when it is 1 to 128 printable ASCII bytes, else 32 hex digits made up. `handle` takes it in its call, and the answer carries it in `X-Request-Id`.
- The log: every command's request is one JSON line on stderr, `{"request_id", "client", "method", "path", "status", "ms"}`; stdout keeps the one line `serve` prints as it starts.

#### In Rust

- The builds are cargo features of the binary crate. A release ships the all-in-one build ([release](help:release)). A client build is `--no-default-features --features remote`, with no `rusqlite` and no `handle` crate in it.
- The body is the `Request` as serde writes it; a group's command is the runtime's `SessionCommand` or `JobCommand`. A caller of an open path is `anyone()`; `handle` decides from `call.identity`, and `call.path` is the path.
- No async runtime: the runtime serves each connection on a `std::thread` of its own, and `ureq` calls; no `tokio`.
- `help openapi`'s schemas are derived by `schemars`.

##### A tool made by hand

- Its features, under `[features]` of the binary crate's `Cargo.toml`, the builds above: `default = ["local"]`, `local = ["dep:<name>-service"]`, `serve = ["local", "agent-cli-runtime/serve"]` and `remote = ["agent-cli-runtime/serve"]`. So that no build lacks a transport, its `lib.rs` says `#[cfg(not(any(feature = "local", feature = "remote")))] compile_error!("no transport: build with the feature `local` or `remote`");`.
- The `Request` and `Answer` of its pure crate derive serde's `Serialize` and `Deserialize`, and `schemars::JsonSchema` for `help openapi`. The `Answer` implements `agent_cli_runtime::Outcome`, its exit code and the HTTP status a server answers it with, and `From<agent_cli_runtime::Refusal>`, for a call refused before `handle` answers.
- The `Request` is a type of its own, never the clap enum: agent-help's shared flags (`agent_help::DryRun`, `All`, `DbUrl`) carry no serde. The binary takes each apart into a plain field, `Command::Add { text, dry_run: agent_help::DryRun { dry_run } } => Request::Add { text, dry_run }`. Read from `ArgMatches`, a flattened `DryRun`'s id is `agent_help::dry_run`.
- The API, one function: `Api::new(&Cli::command(), &["help", "serve"])`. Its second argument names the commands the binary answers itself, never served, each a path without its leading `/`.
- The client: `serve::call(server, &Api::path(&matches), &request)`, `matches` what clap parsed; it answers the `Answer` or the refusal. With no `--server`, the binary calls `handle` in the process.
- The server: `Server::bind(&listen)`, then `server.run(&api(), handle)`; with an authenticator, `Server::guarded` and `run_as`, as Auth says.
- `help api` answers `api().markdown()`, and `help openapi` `api().openapi::<Request, Answer>(own)`, `own` the entries of the tool's refusal table. A guarded tool's is `api().guarded(SCHEMES, OPEN).openapi::<Request, Answer>(own)`: `SCHEMES` the credentials its server takes, `Scheme::Operator(operator::needs_of::<Request>)` with operators and `Scheme::Bearer` with sessions, and `OPEN` the paths its authenticator opens, the same const its `guard` and `bearer` take.

##### Pages

- The page handler: `server.pages(|call, page| …)` before `run_as` (or `run`, `run_streams_as`). `page` is a `serve::Page`: `method()`, `target()` (path and query), `path()`, `headers()` and `body()`, a `Read` the handler bounds itself. It answers a `serve::Reply`: `Reply::new(status, "text/html; charset=utf-8", body)`, and `.header("Location", "/")` for each header besides.

##### Files

- A file parameter is a field of type `agent_cli_runtime::file::FileArg` in its clap command (`#[arg(long)] photo: FileArg`, the runtime's feature `files`). Its `Request` holds the `agent_cli_runtime::File` the binary reads from it, `photo.read(LIMIT)`. `serve::call` sends it as multipart.
- One given several times is a `Vec<FileArg>`, and its `Api` says how many it takes, `repeating("screenshot", 5)`. The `Api` takes the size limit, `files_up_to(LIMIT)`, and the bound of a body's files together, `files_together_up_to(BYTES)`.

##### Listening and auth

- `Server::bind` refuses an address but loopback, `not_loopback`.
- The authenticator is `agent_cli_runtime::serve::Authenticator`: `authenticate` reads the request's `Headers` (`bearer()` is the token of `Authorization: Bearer <token>`), and `open` lists the open paths, for which `handle` takes `anyone()`.
- `Server::guarded(listen, authenticator)` listens on any address, and `run_as` (`run_streams_as` with streams) answers each request with `handle` and its `serve::Call`: `call.identity`, `call.client`, and `call.request_id`.
- `Sessions::bearer` is the users' authenticator ([sessions](help:sessions)), `Operators::guard` the operators' ([operators](help:operators)).
- The client sends its credential with `serve::call_with(server, path, &request, &[("Authorization", "Bearer <token>")])`.

##### Behind a load balancer

- `Server::trusting(proxies)` names the trusted proxies; `handle` takes the client's address as `call.client`, and the request's id as `call.request_id`.
- The readiness probe is `Server::ready_when(|| …)`, ready while it answers `Ok`; the drain's bound is `Server::drain_within(bound)`, after which `run` returns.

### `agent-cli help jobs`

A tool with `jobs` runs a long command as a job: a row of its database, run by a process of its own, answered at once and followed later.

- Each command declares itself quick or a job, in its pure package; its help says which.
- A job command answers at once `{"job": "<id>", "status": "queued"}` with exit 0. With `--wait` it waits and answers the job's final `Answer`; `--timeout <seconds>` bounds the wait, and a timeout answers the job's state, `"timed_out": true`, under an exit code of its own: the runtime's `TIMED_OUT`, 3.
- A job is a row of the tool's database, run by `<name> job run <id>` in its own process: spawned detached by the CLI, or by `serve`, with the same code.
- Its subcommands: `job list`, `show`, `wait`, `follow`, `cancel`, `resume`. Served, `wait` is a long poll; `run` is the binary's own, never sent to a server. `follow` is a stream ([streams](help:streams)): the job's events, kept in the database as its command emits them, then its answer.
- The job tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`.

#### Lost and resumed

- The runner beats a lease in the job's row, 10 seconds unless `<NAME>_JOB_LEASE_MS` says otherwise. A job past its lease is lost, and any command that reads it answers so: none has to be running to notice.
- A job is written in idempotent steps, each checkpointed in the database, so the runner that takes a lost job on continues from the last one done.
- A runner takes the job it was spawned for, else the oldest job queued or lost, so the next runner to take a job also takes a killed runner's: on any process, or any server sharing a Postgres store. `job resume <id>` queues a lost job again and spawns its runner at once.
- A step that cannot be repeated (a payment, a message sent) fails the job if it was lost there, with the fix: run it again.
- `serve` resumes its own lost jobs when it starts.

#### How many run

- At most N jobs run at once: by default half the cores, set by a flag or `<NAME>_JOBS` and kept in the database's config. The rest queue.
- Each runner, as it ends, takes the next queued job. There is no daemon: the queue is the database, and the runners are the tool's own processes.
- On Postgres ([database](help:database)) the queue and the cap are every server's: a runner takes a job in a transaction that holds the job table, so each job is taken by one runner and the cap counts them all.

#### In Rust

- A runner's threads are `std::thread`, never an async runtime; the runtime's `jobs::Jobs` runs them, `jobs::Jobs::postgres` on Postgres.

### `agent-cli help streams`

A tool with `stream` has commands whose output is a stream: one JSON event per line, the last line its answer.

- Each command declares itself a stream or not; its help says which.
- A stream command's stdout is NDJSON: one `{"event": …}` per line, then its `Answer` as the last line. The exit code is derived from that last line, as any command's is from its answer ([output](help:output)).
- Its `handle` also takes a reader and an event sink. Locally the reader is stdin and the sink is stdout. The reader is fed a chunk at a time, never read to its end at once, so a stdin of any length streams through in bounded memory.
- An event that cannot be written, its reader gone (`| head -1`, a client that left), refuses `closed`: the command stops there and the process ends quietly, nothing on stderr.
- Remotely, the client sends a chunked request body, the `Request` as its first line and then stdin as it is read, and the server answers a chunked body, status 200, each line as it is emitted: both NDJSON, the answer byte for byte what the CLI prints locally. Both bodies flow at once, so the client is the runtime's own socket, not an HTTP client that sends a whole body before it reads. Once the command has answered, the server shuts its side and reads the rest of stdin, dropped, until the client ends it or closes, a few seconds at most, then closes: closing with stdin unread would reset the connection, and the client would lose the end of the answer. The client closes as soon as it has the answer, so a stdin that never ends (a terminal's) does not keep the stream open.
- `<name> help api` marks each stream's path.
- `job follow` streams a job's events by reading them from the database ([jobs](help:jobs)): the runner keeps each event its command emits as a row.
- `changes --follow` streams the store's changes as their writes commit, read from the database the same way ([database](help:database)): every tool with a store has it, whether or not it chose `stream`.
- No SSE, no WebSocket. A browser client, once one exists, gets an SSE encoding derived from the same events, `changes --follow`'s among them.

#### In Rust

- A stream's reader never calls `read_to_end`, and its client is not `ureq`, which sends a whole body before it reads. The runtime's `stream::Events` is the event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it.
- A stream command's `handle` takes `input: &mut dyn BufRead` and `events: &mut Events<'_>` beside its `Request`; `events.emit(&event)?` writes one `{"event": …}` line, flushed, and refuses `closed` once the reader is gone. It answers its `Answer`, which the runtime prints as the last line.
- Locally, `stream::here(&mut input, &mut output, |input, events| handle(request, input, events))` answers the exit code. To a server, `stream::call::<Request, Answer>(server, path, &request, input, &mut output)` does, or `stream::call_with` with headers, such as a credential.
- The server: `server.run_streams(&api, |request, input, events| …)`, or `run_streams_as` with the call first on a guarded one, answers every command, streams or not; the `Api` names which paths are streams, `.streams(&["/count", "/changes"])`.

### `agent-cli help sessions`

A tool with `session` keeps its users' sessions: its login issues a short access token and a refresh token, any of its servers verifies the access token, and the refresh token is traded once for the next pair.

The capability needs a store, `db` or `postgres`, and `serve`: on Postgres every server behind the load balancer verifies, refreshes and revokes the sessions any of them issued ([serve](help:serve)).

#### Issuing

- How a user proves who they are (a password, a code sent to them, another service's token) is the tool's own login command, decided in its own decision record on auth. Once it has verified the user, it has the runtime issue the user a session and answers it, `{"user", "access", "access_expires", "refresh", "refresh_expires"}`, times in milliseconds since the epoch.
- The access token is signed (HMAC-SHA256) and lasts 15 minutes: a server verifies it with the key, then reads one row of the store, its user's last revoke. The refresh token is 32 random bytes; the store keeps only its SHA-256, never the token, and it lasts 30 days. The tool may set both lifetimes.
- The login is open: the tool lists its path among its authenticator's open commands, since its caller has no token yet.

#### The session command

The tool mounts the runtime's `session` command in its command tree and its `Request`, and has the runtime answer it:

- `session refresh --refresh <token>`, open: trades the token for a new pair, marking it used. The token used again is a stolen copy (RFC 9700): it is refused `refresh_reused`, and its whole chain, every refresh token since the login, the caller's newest too, is ended. Its user logs in again.
- `session logout --refresh <token>`, open, the token its proof: ends the session's chain.
- `session revoke --user <id>`: ends every session of the user, and refuses every access token issued to them up to now, on every server sharing the store. Who may revoke is `handle`'s to decide, from the caller's identity.
- Logout and revoke take `--dry-run` and are irreversible ([state](help:state)); a session issued answers `"undo": null`, since its undo, a logout, needs its refresh token, a secret no undo line carries.

Over HTTP each verb has its path, `POST /session/refresh`, `/session/logout` and `/session/revoke`, and its body is the tool's whole `Request` ([serve](help:serve)): the tool's own tag names `session`, and the session command's tag, `verb`, the subcommand, beside its flags, `--dry-run` as `"dry_run": <bool>`, false when left out. The path routes and authenticates; the body is the command `handle` takes. With the skeleton's `Request`, tagged `command`, the bodies are:

- refresh, sent with no `Authorization`, answering the shape the login does: `{"command": "session", "verb": "refresh", "refresh": "<token>"}`
- logout, sent with no `Authorization`: `{"command": "session", "verb": "logout", "refresh": "<token>", "dry_run": false}`
- revoke, sent with `Authorization: Bearer <access>`: `{"command": "session", "verb": "revoke", "user": "<id>", "dry_run": false}`

`<name> help openapi` describes them.

The session command answers, untagged, one of two: issued, `{"user", "access", "access_expires", "refresh", "refresh_expires", "changed": true, "undo": null, "irreversible"}`, for a refresh, and ended, `{"ended", "changed", "undo", "irreversible"}`, for a logout or revoke, `"ended": 0, "changed": false` and no `undo` or `irreversible` when it ended nothing. The tool's `Answer` holds that reply as one of its kinds, ahead of any kind that would read its JSON; a refusal answers the refused shape, as every command's does.

An access token is not revoked by a logout: it admits until it expires, at most its lifetime. A revoke moves its user's "not before" to now, and a server refuses every access token issued before it.

#### A client

A client, the tool's `remote` build or an app in another language, holds both tokens and keeps the session alive itself:

- On the wire, it sends each command to its path with its body, as "The session command" lists them.
- A client build takes the runtime's session command and its answers alone, with no store.
- It refreshes before `access_expires`, or on a call refused `credential_expired` and then sends that call again, once. It keeps the new refresh token at once: the old one is used up.
- One refresh at a time per session: two sent at once with the same token are a replay, and the second ends the whole chain, `refresh_reused`. A client with several calls in flight shares one refresh among them.
- A refresh refused `refresh_reused`, `bad_credential` (the session ended) or `credential_expired` (the refresh token is past its 30 days) is final: the client drops both tokens and sends its user to the login again.

#### Verifying

- The runtime's bearer authenticator is the tool's authenticator ([serve](help:serve)), given the tool's open commands, such as `/login`: its identity is the user an access token in `Authorization: Bearer <access>` names, and none for a caller of an open command. `/session/refresh` and `/session/logout` are open without being listed.
- A missing token is refused `no_credential`, an expired one `credential_expired`, and a forged, unknown-key or revoked one `bad_credential`, each 401.

#### Keys

- The signing keys come from the environment, `<NAME>_SESSION_KEYS`, out of the tool's secrets (its optokens profile): `<id>=<key>`, comma-separated, each key at least 32 random bytes in base64 (`openssl rand -base64 32`). Without it the sessions are refused `no_session_keys`; a malformed list `bad_session_keys`.
- The first key signs and every key verifies, the token naming its key's id. To rotate, put the new key first and keep the old after it until the access tokens it signed have expired, then drop it; every server gets the same list.

#### The store

- The session tables are the runtime's, migrated after the tool's own steps, their version kept in the table `runtime_config`: `session_refresh`, one row per refresh token, by hash, with its chain, user, expiry and whether it was used or ended, and `session_revoked`, each revoked user's "not before". Expired rows are dropped as sessions are issued.
- A refresh locks the token's row before it decides, so two servers given the same token at once rotate it once and see the second as the replay.

#### In Rust

- The login, once it has verified the user, calls `Sessions::issue(user)` and answers the session it returns. `Sessions::lasting(access, refresh)` sets both lifetimes, the only way to: no environment variable or configuration changes them, and the skeleton's login does not call it, so a tool `agent-cli new` made keeps 15 minutes and 30 days until its own code says otherwise, and the login's path is listed among `Bearer`'s open commands.
- The tool mounts the runtime's `SessionCommand` as `Session(SessionCommand)` in its clap tree and its `Request`, and answers it with `Sessions::answer`. The bodies above are those of the skeleton's `#[serde(tag = "command")]`, `SessionCommand` tagged `verb`.
- `Sessions::answer` answers a `Reply`, untagged: `Issued(Issued)` for a refresh, `Ended(Ended)` for a logout or revoke. The tool's `Answer` holds it as a variant, `Session(Reply)`, ahead of any variant that would read its JSON, with `From<Reply>` so `Sessions::answer(command)` answers it.
- A Rust client takes the runtime's feature `session-command` alone, the command and its answers, `Issued` and `Ended`, with no store, and sends `Request::Session(SessionCommand::Refresh { refresh })` with `serve::call`.
- `Sessions::bearer(&["/login"])` is the tool's `Authenticator`: its identity is `Option<String>`, `None` for a caller of an open command.

### `agent-cli help operators`

A tool with `operators` is run by its operators, the people of its back office and the AI they drive, through its client (`remote`, [serve](help:serve)): each holds a credential of their own with a role, each command declares the role it needs, every write is a row of an audit only ever appended to, and an irreversible command answers its plan before it runs.

The capability needs a store, `db` or `postgres`, and `serve`: the generator's `new --with operators` and `add operators` bring `serve`, and `db` when the tool has neither store. It is the runtime's part `operators`. Its credentials are an operator's, apart from the users' sessions ([sessions](help:sessions)): a tool may have both, and then its server's authenticator verifies either, an operator's credential first, a user dispatched as `user:<id>` with the least role.

#### Credentials and roles

- `operator issue --operator <name> --role <role> [--days 30]` issues one person a credential, `op_` and 32 random bytes; the store keeps only its SHA-256. The answer shows the token once.
- The roles are `reader`, `support` and `admin` unless the tool gives its own, least first: each admits every command the roles before it admit. A role the list lacks is refused `unknown_role`.
- `operator revoke --operator <name>` ends every credential of a person, on every server sharing the store; `operator list` lists them, never a token. A revoked credential is refused `bad_credential`, an expired one `credential_expired`.
- The `operator` command needs the tool's highest role. The first admin is issued in the process, on the host that holds the store: a local run is the operator `local:<login>`, with the highest role.

#### Each command's needs

- The tool's `Request` declares, for each of its commands, in one match that names every one, whether it reads, writes or is irreversible, and the least role that may call it; and gives an irreversible command's `--confirm` out. The runtime's `operator` command declares its own; the tool's match delegates to it.
- Every command runs through the runtime's dispatch, which takes the operator, the path and the request and calls `handle`: a role below the one the command needs is refused `role_needed` (403), naming the role it needs, before `handle` runs.
- The server's authenticator is the runtime's guard: its identity is the operator, `{name, role, ai_session}`, from the request's `X-Operator-Token`, or none for a caller of an open command, which the tool runs without dispatch. The call carries the command's path.

#### The audit

- Every call of a write, and every call that asks to reveal its personal fields (below), answered or refused, is one row of `operator_audit`: `{at, who, role, ai_session, command, request, answer, plan, revealed}`, the request's JSON without its `--confirm`, the answer's first 1024 bytes with its personal fields masked, the plan it answered or ran, and whether the answer was given whole. A read that does not reveal is not audited.
- The table refuses every update and delete (a trigger on each store, truncate too on Postgres): it is only ever appended to. A row that cannot be written is logged instead, one JSON line on stderr.
- `operator audit [--operator <name>] [--limit 100]` answers it, newest first.
- A request carries no secret: its audit row keeps it whole. A file it carries ([serve](help:serve), "Files") is kept as `{part, name, content_type, bytes}`, `bytes` its length, never its bytes; the plan of an irreversible command hashes the request so too. An answer's secret, a credential its caller is answered once, is marked in its schema, `"x-secret": true`, and its audit row keeps it `[redacted]`: `operator issue`'s `token` is so marked.

#### Irreversible commands: plan, then confirm

- `handle` takes a mode beside the request: plan answers what the command would do, as its `--dry-run` does, and changes nothing; run does it.
- Without `--confirm`, an irreversible command answers `{"plan": <its answer as a plan>, "plan_id": "plan_…", "plan_expires", "confirm": "--confirm <plan_id>", "changed": false}`. With `--confirm <plan-id>` beside the same arguments, the runtime plans it again and runs it only when the same operator, command, request and plan hold, within 5 minutes unless the tool says, once. A plan id starts with `plan_`, as a credential starts with `op_`, so `--confirm` never reads it as a flag. Otherwise it is refused: `no_plan` (404), `plan_used`, `plan_expired` or `plan_changed` (409), and nothing runs.
- A plan is compared as JSON: what the world would see done, never a time or anything else that changes between two plans of the same world. A plan that changed is one the operator has not read.
- The command takes the runtime's `--confirm` among its arguments and in its `Request`.

#### The client

- The client sends the operator's headers with every call: `X-Operator-Token` from `<NAME>_OPERATOR_TOKEN`, else that field of the optokens profile named after the tool (`optokens get <name> --field <NAME>_OPERATOR_TOKEN`), and `X-AI-Session` from `<NAME>_AI_SESSION`, the id of the AI session that runs it, which its audit row keeps.
- A tool whose secrets are in its project's profile, named otherwise (one profile per repo, the tool a binary in it), sends the same headers, the credential read from `optokens get <profile> --field <NAME>_OPERATOR_TOKEN`. The variable keeps the tool's name.
- A client build takes the runtime's `operator` command, its answers and the headers alone, with no store.

#### Personal fields

An answer read by the AI that drives a client leaves the server: its personal information goes to the model's maker, and abroad. So every personal field is masked unless revealed.

- A tool marks each field of its `Answer` types that holds personal information in its JSON Schema, `"x-personal": "<kind>"`, on the field or on a type of its own; `help openapi` shows the mark. The kinds: `phone` keeps its last 4 digits (`*******5678`), `email` the first character and the domain (`z***@example.com`), `name` its first character (`张**`); any other kind, `text` for free text among them, is replaced whole, `[redacted]`.
- The runtime's dispatch masks the answer of every command, by the marks of its `Answer` type, in any kind it could be, and an irreversible command's plan too, before it leaves. A mark on a field that is not text makes the answer `unredactable` (500), and nothing of it is sent.
- `--reveal`, a global argument of the tool's, sends `X-Reveal: true`: the fields come whole to a role that may reveal them, the tool's highest unless it says, and the call is a row of the audit, `revealed` true. A role below it is refused `reveal_forbidden` (403), and that call is a row too.

#### The models that may drive a client

- A server whose operators may only reach some models (one in China admits only the models registered there) lists them in `<NAME>_AI_MODELS`, comma-separated, or in its code. A client then declares its model, `X-AI-Model` from `<NAME>_AI_MODEL`, which the operator's headers carry; one not listed, or none declared, is refused `model_not_allowed` (403) before any command runs. With no list, any model is admitted.

#### In Rust

- The runtime's feature is `operators`. A tool's own roles are given with `Operators::with_roles`, and a local run is `Operators::local()`.
- The tool's `Request` implements `operator::Operated`, one exhaustive `match` of its commands: `needs()` answers `Needs::read(role)`, `Needs::write(role)` or `Needs::irreversible(role)`; `confirm()` takes an irreversible command's `--confirm` out, `None` for any other. The runtime's `OperatorCommand` implements it; the tool's match delegates to it.
- Every command runs through `Operators::dispatch(&operator, path, request, |request, mode| handle(request, mode))`.
- The server's authenticator is `Operators::guard(open)`: its identity is `Option<Operator>`, `None` for a caller of an open command. `call.path` is the command's path.
- An answer's secret is marked `#[schemars(extend("x-secret" = true))]`.
- The mode is `Mode::Plan` or `Mode::Run`. A plan's lifetime is `Operators::planning_for`. The command flattens `operator::Confirm` into its arguments and its `Request` (`#[command(flatten)] #[serde(flatten)] confirm: Confirm`).
- The client sends `operator::headers(name)` with every call (`serve::call_with`); a tool whose profile is named otherwise sends `operator::headers_from(name, profile)`. A client build takes the runtime's `operator-command` feature.
- A personal field is marked `#[schemars(extend("x-personal" = "<kind>"))]`; `Operators::dispatch` masks. `--reveal` is `operator::Reveal`, flattened into the tool's global arguments; the role that may reveal is set with `Operators::revealing_to(role)`. The models a server admits may be given with `Operators::admitting_models`.

### `agent-cli help support`

A tool with `support` answers its users: a user sends feedback from the app, with screenshots and diagnostics, which opens a ticket; the operators read, reply to and close tickets; a reply lands in the user's inbox, beside the tool's own system messages, and the tool pushes it to their devices.

The capability needs a store, `db` or `postgres`, `session`, whose users send feedback and own an inbox, and `operators`, who answer: the generator's `new --with support` and `add support` bring them, with `serve`, and `db` when the tool has neither store. It is the runtime's part `support`. This topic is the contract of every client of it, an app in another language among them: `<name> help openapi` derives the same paths, bodies and answers from the runtime's types.

#### The command

The tool mounts the runtime's `support` command in its command tree; the binary reads it, with its files, into the tool's `Request`, within the limits below, and `handle` has the runtime answer it, given who calls and the mode ([operators](help:operators)). The tool's `Answer` holds the runtime's reply ahead of any kind that would read its JSON; the tool's declaration of each command's needs delegates to the runtime's for `support`.

Who calls is one of three, from the tool's caller: a user, for a user's session; an operator, for an operator's credential or a local run; anyone, for an open command. A user is dispatched as an operator of the least role ([operators](help:operators)), so the role admits them, and the runtime refuses what is not theirs: `forbidden`.

#### Paths, bodies and answers

Each verb is `POST /support/<verb>`. Its body is the tool's whole `Request`: the tool's own tag names `support`, and the support command's tag, `verb`, the subcommand, beside its flags. With the skeleton's `Request`, tagged `command`:

- `/support/feedback`, a user's: `multipart/form-data`, the part `request` `{"command": "support", "verb": "feedback", "text": "<text>", "screenshot": ["screenshot", …], "diagnostics": "diagnostics"}`, each file the name of its part, and a part `screenshot` for each screenshot, in order, and one part `diagnostics`, each with its `filename` and `Content-Type` ([serve](help:serve), "Files"); `screenshot` and `diagnostics` are left out when there are none. It answers `{"submitted": <ticket>, "attachments": <n>, "changed": true, "undo": null, "irreversible"}`.
- `/support/inbox`: `{"command": "support", "verb": "inbox"}`, a user's own, or `"user": "<id>"` beside it, an operator's to give. It answers `{"messages": [{"id", "kind", "ticket", "text", "at", "read"}], "unread": <n>}`, oldest first: `kind` is `reply`, support's reply to the ticket `ticket`, or `system`, the tool's own, `ticket` null; `read` whether its user marked it; `unread` how many are not.
- `/support/read`, a user's: `{"command": "support", "verb": "read", "message": <id>, "dry_run": false}`. It answers `{"read": <id>, "changed": true, "undo": null, "irreversible"}`, or `{"read": <id>, "changed": false}` when it was read before. A message not in the caller's inbox is refused `no_message` (404).
- `/support/tickets`, an operator's, the role `reader`: `{"command": "support", "verb": "tickets", "state": "open", "user": "<id>", "limit": 100}`, each filter left out for any. It answers `{"tickets": [{"id", "user", "state", "text", "attachments", "replies", "at"}]}`, newest first, `state` `open`, `answered` or `closed`.
- `/support/show`, an operator's, `reader`: `{"command": "support", "verb": "show", "ticket": <id>}`. It answers `{"ticket": {"id", "user", "state", "text", "at", "closed", "attachments": [{"id", "kind", "name", "content_type", "bytes"}], "replies": [{"message", "text", "at", "read"}]}}`, `kind` `screenshot` or `diagnostics`.
- `/support/attachment`, an operator's, `reader`: `{"command": "support", "verb": "attachment", "attachment": <id>}`. It answers `{"ticket", "attachment": {…}, "base64"}`, the file's bytes in base64.
- `/support/reply`, an operator's, `support`, irreversible: `{"command": "support", "verb": "reply", "ticket": <id>, "text": "<reply>"}`, and `"confirm": "<plan_id>"` to send it. Without it, it answers the plan, `{"plan": {"replied": <ticket>, "user", "text", "changed": true, "undo": null, "irreversible"}, "plan_id", "plan_expires", "confirm", "changed": false}`, and sends nothing; with it, the plan's answer ([operators](help:operators), "Irreversible commands").
- `/support/close`, an operator's, `support`: `{"command": "support", "verb": "close", "ticket": <id>, "dry_run": false}`. It answers `{"closed": <ticket>, "changed": true, "undo": null, "irreversible"}`, or `{"closed": <ticket>, "changed": false}` when it was closed.

Times are milliseconds since the epoch. A user sends with `Authorization: Bearer <access>` ([sessions](help:sessions)), an operator with `X-Operator-Token` ([operators](help:operators)). A ticket of no such id is refused `no_ticket`, an attachment `no_attachment` (404); an operator's inbox without `user`, `no_user` (400).

#### Limits

- The text of feedback and of a reply is trimmed and at most 4000 characters: none is `empty_text`, more `text_too_long`. At most 5 screenshots, each `image/…`, and one diagnostics file of any type, each at most 8 MiB: `too_many_screenshots`, `not_an_image`, `too_large` (413).
- They are the runtime's limits, which a constant of the tool's core may lower, each of them, never raise. The binary reads files with them, the server is held to them, and the tool's API takes them, the file's size and the number of screenshots, so a server refuses a sixth part `screenshot` `bad_request` and bounds the body by every part.

#### Tickets and the inbox

- A ticket is `open` until support replies, `answered` once it has, and `closed` once `close` closed it; a reply to a closed ticket still reaches its user and leaves it closed. Feedback is never withdrawn, and a ticket never opened again: the user's next feedback opens another.
- The inbox and its unread state are the backend's, so every device of the user reads the same. The tool may put a message of its own, `kind` `system`, such as a renewal's reminder, beside support's replies; it pushes nothing.
- A tool that deletes a user's account deletes their support with it, by the runtime's call for it, never by naming its tables: `Support::delete_user` deletes the user's tickets, those tickets' files and their inbox in one transaction, and answers how many of each; `Support::delete_user_in` does the same with the tool's own transaction, the one that deletes the rest of the account, and goes with its commit or rollback. On Postgres the tool begins that transaction on the client itself (`BEGIN`), since a `postgres::Transaction` lends no client.
- Feedback is not a row of the audit, as a refresh is not: its request holds what the user gave and their files, which a row would keep whole. A mark read, a reply and a close are.

#### Replies are pushed by the tool

The runtime has no push. The tool gives it a push of its own, which a confirmed reply calls once, inside the reply's transaction, before it commits, with the store's connection in that transaction, SQLite's or Postgres's: the push queues with it in the tool's own table, so a push is queued if and only if its reply is. Its refusal rolls the reply back, and the reply answers it. A plan never calls it. The tool sends what it queued after the commit, its own job.

#### Personal fields

What the user gave is personal ([operators](help:operators), "Personal fields"): a ticket's `text`, each attachment's `name` and an attachment's `base64` are marked `text`, and an operator reads them `[redacted]` unless `--reveal` by a role that may. What support wrote, a reply's text and its plan, is never masked: the person reads a reply whole before confirming it.

#### The store

The support tables are the runtime's, migrated after the tool's own steps, their version kept in `runtime_config`: `support_ticket`, `support_attachment`, the files' bytes beside their ticket, and `support_message`, the inbox.

#### In Rust

- The tool mounts the runtime's `SupportCommand` as `Support(SupportCommand)` in its clap tree; the binary reads it into `Support(SupportRequest)` of its `Request` with `command.request(LIMITS)`, and `handle` answers it with `Support::answer(&who, request, mode)`. Its `Answer` holds `Support(support::Reply)`, with `From<support::Reply>`; its `Operated` match delegates to `SupportRequest::needs` and `confirm`.
- `who` is `support::Who`: `Who::User(id)`, `Who::Operator` or `Who::Anyone`.
- The bodies above are those of the skeleton's `#[serde(tag = "command")]`, `SupportRequest` tagged `verb`.
- The limits are `support::LIMITS`, lowered with `LIMITS.lowered(text, screenshots, file)`; `Support::limited_to` holds the server to them, and the `Api` takes `files_up_to(LIMITS.file)` and `repeating("screenshot", LIMITS.screenshots)`.
- `Support::notify(user, text)` puts a system message in a user's inbox.
- The push implements `support::Push`, `queue(&self, tx, reply: &Pushed) -> Result<(), Refusal>`, given with `Support::pushing(push)`; `tx` is `Tx::Sqlite(&Connection)` or `Tx::Postgres(&mut Client)`.
- What the user gave is `support::Given`, marked `text`.

### `agent-cli help alignment`

A tool is kept aligned with these rules by its generator, the tool that writes a tool's skeleton in its language: it reads a tool's repository and answers how it has drifted, each drift with its fix.

- The generator's `doctor` reads any tool's repository and answers its drift from the current rules, each finding with its rule and its fix: from its tool file and the skeleton's headers where the generator's `new` made the tool, from the repository alone where it was made by hand.
- A deliberate departure is declared in the tool's tool file, a `[[departure]]` with `rule`, the code `doctor` names, and `adr`, the path of the decision record that decides it, which must exist. A declared departure is no drift. One only written in a decision record's prose is drift: prose cannot be checked.

  ```toml
  # The tool only reads: its `changed` says a watched page differs, not that it wrote.
  [[departure]]
  rule = "state"
  adr = "docs/adr/0007-changed-is-what-a-read-found.md"
  ```

  A departure silences every finding of its rule, later ones included, not only the one it was written for. Its decision record holds:

  - the rule departed from, by its code;
  - what the tool does instead, and why;
  - the options considered, keeping the rule among them, and why each was not taken;
  - what else goes quiet: the rule's other findings, which `doctor` no longer answers here (above, those on the first write the tool gains);
  - how to undo it: what to change so the tool keeps the rule, then delete the `[[departure]]`.

- Of [state](help:state)'s rules for writes, `doctor` reads one part from the source, `state`: a tool whose sources (its tests aside) answer `changed`, a boolean field or key so named, writes, but not where the source shows the key's value to be a number (a count and no write's answer), binds it to no boolean, or takes it from a field that the tool's sources declare, in any package, and never as a boolean, nor where the field is a row's, a type the sources hold only as the element of another answer's list (it tells of the thing listed), and then some source must build an `undo` or an `irreversible`, and some command take `--dry-run`. It reads the tool whole, not each write: it does not see a write that answers no `undo` beside one that does, a write that answers `changed` only in its rows, nor whether an `undo` puts the world back, a write is idempotent and whole, or an `undo` line carries a secret. Those the tool's tests hold.
- What a write appends to the store's changes ([database](help:database)) is held by `doctor`, not by a type: the store hands a tool its driver's connection, whose transactions commit and whose statements commit alone, so no type of the runtime's can refuse a write that skips the call. `doctor` reads it from the source, `changes`: in a tool with a store, each function, its tests aside, that commits a transaction must append in it, else it is drift naming its file, line and function, with the fix. A function appends too when it calls a function of its package that appends, itself or through such a call. It does not see a write that commits outside a transaction.
- The generator's `next --all` answers the same drift as tasks, in the form factorium's idle runs file (as `slimfit`, `truefit` and `docfit next --all` do): one per drift that lands alone, the skeleton's as one. The generator never files an issue itself.
- Each file the generator's `new` writes, but the tool file, is headed by one comment line that names the generator, the skeleton's version and the hash of what it holds, and says in one sentence that the generator's `upgrade` rewrites the file while the hash matches the rest of it and that deleting the line keeps the tool's edits. No generator writes "do not edit" on a file of its skeleton: a tool may edit any of them, by deleting the line first. While the file holds that hash, it is the skeleton's. To make it the tool's own, delete the line; edited under the line, it is neither, and `doctor` says so, its fix the two ways out: delete the line to keep the edits, or take the skeleton's back. A file the generator rebuilds from a source the tool owns (a plan, a model) is no file of the skeleton, and its header says what to change instead. The Postgres script ([database](help:database)) is never the tool's own when only its manifest's take of the runtime's `cluster` keeps it, `postgres` unchosen: unheaded, it is a hand copy that nothing keeps at the tool's pin, and `doctor` says so, `upgrade` writing it headed. The hash is no content: one whose rest is what this generator writes, at its pins or at the pins the tool holds, or what the tool's older skeleton wrote at those pins where this machine holds its templates, is the skeleton's whatever its header's hash, so a pin set by hand under the header is the generator's `upgrade`'s to rewrite, header and all, not an edit. A tool made by hand, no `skeleton` in its tool file, has the files it keeps headed (and an unheaded Postgres script its `cluster` alone keeps) read the same way: stale or edited, `doctor` says so, its fix what the generator's `new` writes there, since `upgrade` writes nothing for it; a file it lacks or keeps unheaded is its own affair.
- The generator's `upgrade`, with `--dry-run` to only say what it would do, rewrites whole each file still the skeleton's, as this generator writes it, the help library and the runtime pinned to its commit, and, if it wrote any, records the skeleton's version in the tool file. A file whose rest under its header is what this generator writes is current whatever skeleton its header names: a raise that changes only what the tool lacks, a template of another capability, is neither a `doctor` finding nor a write. What the tool's own files need, it only reports: a root manifest of the tool's own that lacks a dependency the skeleton's member manifests take from the workspace is a finding naming the line to add, as the skeleton's root writes it, and `doctor` answers the same, `workspace_dependency`, on a tree already so. A member manifest still the skeleton's that this skeleton writes without a dependency a source of the tool's own in its package still uses is written all the same, as every file of the skeleton's is, and is a finding naming the manifest, the dependency and those sources, `dropped_dependency` in `doctor`: drop the uses, or make the manifest the tool's own and keep the dependency there.
- The generator's `add <capability>` is `upgrade` with one more capability chosen ([capabilities](help:capabilities)): on a tool whose files are all still the skeleton's, it writes what `new --with` them all writes.

#### In Rust

- The generator is agent-cli ([capabilities](help:capabilities)), and the skeleton's header is `agent-cli skeleton <version>, <hash>: agent-cli upgrade rewrites this file while the hash matches the rest of it; delete this line to keep your edits.` A file headed as skeletons before 24 headed it, `generated by agent-cli, do not edit: skeleton <version>, <hash>`, is read the same way, and `upgrade` rewrites it with today's header while its hash holds.
- `doctor`'s `crates` reads how a tool splits into crates ([crates](help:crates)) from its manifests and each crate's `src/`, without a build: a binary crate (`src/main.rs`) with no effect library crate (a `src/lib.rs` with no `src/main.rs`, not `[package.metadata.flux]`) apart from it holds the effect code, and is drift whose fix names the crate to add, `<name>-service`, and what moves into it; so are two effect library crates, and a `src/main.rs` that declares a module or a function beside `main`. A tool made by hand is where this goes unseen otherwise, since `agent-cli upgrade` writes nothing for it.
- `doctor`'s `handle` reads the tool's sources, its tests aside, without a build, for the command as data through one function ([handle](help:handle)): a `struct` or `enum` `Request` whose attributes derive `Deserialize` in a pure crate, and a `fn handle(` outside the pure crates whose parameters name `Request`. With `serve`, a `struct Request(Map<…>)` or `(Value)` is drift, and so is a `try_get_matches_from` whose argument is a `request`, or a name bound by `let` from one, in the same source; with `operators`, each `impl Operated for` names `Request` in a pure crate. Its findings on one tool are one drift, so one task.
- `doctor`'s `release` reads a released tool's `packaging/release.sh` and `gate.sh` only where the tool owns them, not headed as the skeleton's, which `upgrade` keeps current ([release](help:release)): each mode the help names, `build`, `check`, and `serves` with `serve`, is a `case` arm of the script (`check)`, `"build" | dist)`), and a line of the gate, not a comment, runs `release.sh check`. A tool with no `packaging/release.sh` is one finding, to write it, and neither is read. A tool that declares `release = "macos"` in `agent-cli.toml`, macOS released alone, is asked for no `check`, in the script or the gate, and for all the rest: that is no departure, and a `[[departure]]` of `release` would silence the whole rule.
- `doctor`'s `state` reads `changed` as a field `changed: bool` or a key `"changed"` (the literal followed by `:`; a `"changed"` that is a match arm's value or pattern is no key). A key whose value the source shows to be a number (a numeric literal, a `.len()`, a `.count()`) is a count and no write's answer, and so is a local the source binds by `let` to no bool (`let changed = now.changed_from(&files)`, a list); a `let` typed `bool`, bound to `true`, `false`, a negation or a comparison is a bool, and so is a name typed `changed: bool` anywhere. Nor is a field path (`"changed": w.new.changed`) a write's answer where some struct of the tool's sources, in any crate, declares a field of its last name (`pub changed: u64`) and no struct declares one whose type names `bool`; a field no source declares, one of a dependency's struct, stays a write's. A field `changed: bool` of a row is none either, as `Standing`'s in `struct Pictures { pictures: Vec<Standing> }`, the answer of a read: a row is a struct that another struct or enum of the tool's sources holds as the element of a `Vec`, and that none holds, and no function answers, any other way (`Answer::Moved(Standing)`, `-> Result<Standing, Refusal>`), its name declared once. So a write that answers a list of rows with `changed` is read by the `changed` it answers itself beside them, as [state](help:state) asks; one that answers it only in its rows goes unseen.
- `doctor`'s `changes` holds a tool with a store: `db` or `postgres` in `agent-cli.toml`, or a source, its strings and comments aside, that opens the runtime's store (names `db::Store` or `pg::Store`) or mounts `changes`. A driver alone, `rusqlite` or `postgres` in a manifest, is no store: a client of another tool's store (a deployer, a migrator, a backup) leaves `changes` to that tool, and an event log of a tool's own, kept on a driver and not through the runtime's store, is its history and is not asked to mount `changes`. In a tool with a store, each function that commits a transaction must append in it (`.append(`). A commit is a transaction's when the function answers its failure, `.commit()?` or `.commit().map_err(`; a method named `commit` that answers a value, such as a getter of a sha, is none. A schema migration is no write: a function that sets the store's version (`PRAGMA user_version` on SQLite, the `store_version` row on Postgres), as the runtime's own migration does, needs no append. Nor is a wipe: a function that takes `Store::wiped_tables()` and deletes rows (`DELETE FROM`) empties `changes` with the tool's tables, as [database](help:database) says, and appends nothing. It reads each function from its `fn` to the next; a call (the name, then `(`) to a function of the same crate, the sources under one `src/`, that appends, itself or through such calls, is its append. A tool with a store none of whose sources, their strings and comments aside, names `ChangesCommand` or calls `Changes::answer` mounts no `changes` command: that is a finding of its own, answered first, and each write's finding then points at it, so `next` files them as one task, adopting the log, not as an append per write that no command reads.
- The tool file is `agent-cli.toml`, at the tool's root, `new` writes it and `upgrade` keeps it; a tool made by hand writes its own, with no `skeleton`, as agent-cli's own does. Its keys:
  - `name`: the tool's name, its binary's and its crates' prefix.
  - `skeleton`: the number of the skeleton the tool was made from or last upgraded to; absent in a tool made by hand, which `upgrade` refuses `no_skeleton`.
  - `with`: the capabilities the tool chose, such as `["db", "serve"]` ([capabilities](help:capabilities)).
  - `release`: `true`, all five platforms; `"macos"`, the macOS universal binary alone; `false`, no release ([release](help:release)).
  - `in_repo = true`: the tool is a subdirectory of another repository, as `new --in-repo` wrote it.
  - `[[departure]]`, any number: `rule`, a code of `agent-cli doctor --help`, and `adr`, the path of the decision record that decides it, as above.
  - `[[taken]]`, any number: `file`, the path of a file of the tool's own, and `skeleton`, the skeleton whose change it took in its own words, or by hand beside context of its own, which `upgrade`'s `"diff"` shows and the file does not hold as written (`agent-cli upgrade --help`). `upgrade` counts that change taken, as when the file holds it as written; a `doctor` finding, `taken`, names one whose file is not there or whose skeleton is missing or newer than this agent-cli's, and one, `untaken`, each file of the tool's own that lacks such a change neither held nor recorded, so `next` answers it as a task before a cut finds it.
- The root manifest is the tool's `Cargo.toml`, and a source uses a dependency by `<dep>::` or `use <dep>`. The pins `upgrade` writes are agent-help's and agent-cli-runtime's.

### `agent-cli help bump`

Moving a tool to a newer agent-cli: what can reach the tool, the commands in order, and how to read what changed between two pins.

Nothing here needs a checkout of agent-cli: cargo's clone holds both commits, and the installed binary holds the rules and the skeleton.

#### What reaches a tool

- **Its libraries**, at the commit its manifests pin: agent-help, with `agent-help-derive`, and, for a tool that takes it, agent-cli-runtime, with `agent-cli-runtime-pure`. Only a change to these crates' sources can change how the tool builds or runs, and one more pin: they depend on Flux's crates (`flux-rs`, `flux-core`, `flux-alloc`) at the revision agent-cli's root `Cargo.toml` pins under `[workspace.dependencies]` at that commit, which the tool's own Flux pin must equal, or its `Cargo.lock` holds two of each. The tool's pin follows the installed flux-toolchain ([flux](help:flux)), and agent-cli moves its own with the same toolchain, so they differ only while one of the two lags: `grep -c 'name = "flux-rs"' Cargo.lock` answers `1` when they agree. No other pin of agent-cli's reaches the tool.
- **The rules and the skeleton**, through the installed `agent-cli`: `agent-cli upgrade` writes the skeleton's files, and `agent-cli doctor` names the drift it can read from the new rules, each with its fix.
- **The release**, by hand, for a released tool whose `packaging/release.sh` is its own, not headed as the skeleton's: a landing that changes [release](help:release) or agent-cli's `packaging/release.sh`, the one the skeleton gives, changes what that script must do. `upgrade` never writes it, and `doctor` reads only which modes it has, not what they do, so no finding is no sign that it is current: read the change, below, and write the same behaviour into the tool's script, and into `factorium.toml`'s `[cut]` what runs it there, such as the `wait` that a cut split in two modes takes. A cut that waits for no run on GitHub is not split and takes no `wait` ("What a cut does" there).
- A landing that changes only agent-cli's own tests, gate, records of mutants or decision records leaves the tool nothing to adapt: move the pin and say so in the commit.

#### The steps

1. Have the cut installed: `agent-cli --version` names it, else `brew upgrade sunfmin/tap/agent-cli`. `upgrade` writes, and `doctor` holds the tool to, the commit the installed binary was built from, so any other gives the wrong commit. When the installed one is newer than the cut asked for, the pin still goes to the cut's commit: run the cut's own binary in steps 2 and 6, as "A cut older than the installed one" below says.
2. Move the pin:
   - A tool whose `agent-cli.toml` records a `skeleton`: `agent-cli upgrade`, which writes each manifest still the skeleton's, pins and header both, and answers what the tool's own files need. Edit no pin under a header by hand.
   - A tool made by hand, which `upgrade` refuses `no_skeleton`, and each manifest `upgrade` answers as the tool's own: set `rev` to the full commit on every line that pins agent-help or agent-cli-runtime, all to the same one.
3. Move the lock file: `cargo update --workspace`, with or without agent-cli-runtime. It fetches the commit. Between two commits whose libraries do not differ, it was seen to change only the `source` lines of agent-cli's crates; `cargo update -p agent-help` was seen to also move unrelated packages to another version of a dependency, which its output does not name and `git diff Cargo.lock` shows.
4. Read what changed in the libraries, below. No change: no code of the tool's to adapt to them.
5. For a released tool whose `packaging/release.sh` is its own, read what changed in the release, below, and take each behaviour it lacks into that script.
6. `agent-cli doctor`, the cut's, until it answers no finding the bump brought: a `pin` finding is a manifest step 2 missed; do the fix of each. One that is wrong about the tool is agent-cli's to fix: report it there, with the finding and the code it misreads.
7. Run the checks of [hand-in](help:hand-in): the compiler names each call of the libraries that changed.

#### A cut older than the installed one

`brew upgrade` only goes forward, so take the cut's binary from its release, beside the installed one, which stays as it is. With `v` the cut's version and `p` this machine's platform, `macos-universal`, `linux-arm64` or `linux-x86_64`, this checks the archive against the sha256 the tap's formula gave at that version, and prints `agent-cli <version>`:

```sh
v=<version> p=<platform>
f=agent-cli-$v-$p.tar.gz cut=$(mktemp -d) tap=$(brew --repository sunfmin/tap)
at=$(git -C "$tap" log -1 --format=%H --grep="^agent-cli $v\$")
sum=$(git -C "$tap" show "$at:Formula/agent-cli.rb" | grep -A1 "/$f\"" | sed -n 's/.*sha256 "\(.*\)".*/\1/p')
curl -fsSL -o "$cut/$f" "https://github.com/sunfmin/homebrew-tap/releases/download/agent-cli-v$v/$f" &&
  echo "$sum  $cut/$f" | shasum -a 256 -c - && tar -xzf "$cut/$f" -C "$cut" && "$cut/agent-cli" --version
```

Then step 2 is `"$cut/agent-cli" upgrade` and step 6 `"$cut/agent-cli" doctor`, in the same shell, or by the path the check printed. The bump is held to that `doctor`, not the installed one's: what only the installed one finds comes from a later cut, and is the next bump's.

#### What changed between two pins

Cargo keeps a clone of agent-cli with its history, there once step 3 has fetched the new commit. With `old` and `new` the two full commits, this prints the library files that differ, and nothing when none does:

```sh
old=<commit> new=<commit>
for d in "${CARGO_HOME:-$HOME/.cargo}"/git/db/agent-cli-*; do
  git -C "$d" cat-file -e "$new" 2>/dev/null || continue
  git -C "$d" diff --stat "$old" "$new" -- 'crates/agent-help*/*' 'crates/agent-cli-runtime*/*' ':!*/tests/*'
  break
done
```

- Without `--stat` it is the change itself; `git -C "$d" log --first-parent --oneline "$old..$new"` lists the landings, one line each.
- What changed in the release, for a tool whose `packaging/release.sh` is its own, with the `d`, `old` and `new` above, in the same shell; it prints nothing when nothing did. `help/release.md` says the behaviour, `packaging/release.sh` is one way to write it, and `tests/release.sh` holds the cases to try the tool's own on, and the template `factorium.toml` how `[cut]` runs it:

  ```sh
  git -C "$d" diff "$old" "$new" -- crates/agent-cli-rules/src/help/release.md packaging/release.sh tests/release.sh crates/agent-cli-skeleton/templates/factorium.toml
  ```
- Whether the libraries' Flux revision moved is the same `diff` of `Cargo.toml`, agent-cli's root manifest: a moved `rev` on the `flux-rs.git` lines asks the tool's own Flux pin to move with it, as `agent-cli upgrade` does for a tool `new` made, after `brew upgrade sunfmin/tap/flux-toolchain`.
- Whether the skeleton's number moved: `agent-cli --help` names the installed one's beside `agent-cli upgrade` ("this agent-cli's skeleton, <n>"), `agent-cli.toml`'s `skeleton` the tool's. It asks nothing by itself: what `upgrade` and `doctor` answer, steps 2 and 6, is all it brings, and a tool made by hand has none.
- A rule of `doctor` added or changed: the cut's `agent-cli doctor --help` names each rule and what it reads, and whether one applies to the tool is the cut's `doctor` itself, step 6: its source under `crates/agent-cli-skeleton/src/drift/` needs no reading.
- The rules that changed are the same `diff` of `'crates/agent-cli-rules/src/help/*'`: a generator for another language, which pins the rules that hold in any language, reads `'crates/agent-cli-rules/src/help/common/*'`.
- The skeleton that changed is the same `diff` of `crates/agent-cli-skeleton/templates`, each template named for the file it becomes (`skill/SKILL.md` is `skills/<name>/SKILL.md`, `gitignore` is `.gitignore`, `core/` is `crates/<name>-core/`), and of `packaging/release.sh` and `tests/postgres.sh`, which the skeleton copies whole. A seed, a file `new` writes unheaded (`README.md`, `skills/<name>/SKILL.md`, `.gitignore`, the gate's workflow), is the tool's own from then on: no bump writes it, and `upgrade` answers what the newer skeleton writes there as a finding with its `diff`. A tool made by hand reads that `diff` here instead, and takes into its own file what it lacks.

### `agent-cli help every-tool`

Every tool has a `doctor`, a command that changes nothing, and a stamped `--version`.

- `doctor`: reads everything, changes nothing, names the fix of each finding.
- A command that says what would happen and changes nothing.
- `--version` stamped when it is built: `1.2.3` for a release, otherwise `1.2.3+<commits>.g<commit>[.dirty]`.

#### In Rust

- `--version` says the release `packaging/release.sh` stamps as it builds, in the variable `<NAME>_RELEASE` ([release](help:release)), else Cargo.toml's version. The skeleton writes no `build.rs`: a tool built outside a release says Cargo.toml's version, and no build of it watches git.
- A tool that says `1.2.3+<commits>.g<commit>[.dirty]` outside a release stamps it in a `build.rs` of its own, as agent-cli does. It asks git where its files are and watches them there, never a `.git/HEAD` it builds by hand: in a linked worktree `.git` is a file, and cargo, watching a path that is not there, builds the package anew at every build and replaces its binary, under any test running it.

```rust
use std::process::Command;

/// What `git <args>` printed, trimmed, or `None` where it failed.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    for dir in [git(&["rev-parse", "--git-dir"]), git(&["rev-parse", "--git-common-dir"])]
        .into_iter()
        .flatten()
    {
        for file in ["HEAD", "index", "packed-refs", "refs"] {
            println!("cargo:rerun-if-changed={dir}/{file}");
        }
    }
}
```

### `agent-cli help tests`

A tool is tested by running its real binary against stand-ins for the CLIs it runs.

Test on every change, and before anything else when something is reported broken: then the diagnosis loop comes first ([diagnose](help:diagnose)).

#### Where tests go

- A test crosses the seam a caller crosses: a pure package's public functions, or the binary's arguments, stdout and exit code. One that reaches a private part, or breaks on a refactor that kept behaviour, tests past the interface: move it to the seam.
- Run the real binary, the one built for the test, as a process; assert its JSON and its exit code.
- An expected value comes from outside the code: a literal worked by hand, the spec's example, the other CLI's real output. A property test states a property (a round trip, an order, a bound); one that recomputes the answer the code's way passes by construction.
- A refusal has a test asserting its fix; a write, one that runs it twice, one that kills it midway, and, where it locks, one of many processes at once.
- With `serve` the gate runs the binary's tests twice: in the process, and against one server on one store, in parallel ([serve](help:serve)). So no test counts on a store of its own: it writes values no other test writes, and reads back the ids it was answered, never ids from 1 or an empty list. That server, and each command the gate runs to issue the tests' credentials, runs with `HOME` an empty directory of the gate's own, so nothing installed for whoever runs the gate (a LaunchAgent, a config file) reaches its answers.
- Where the tool can check something of its own repo (its README), the gate runs it there.

#### Stand-ins

- Stand in for each external CLI with a program of the tool's repository placed first on `PATH` (or a script, where the tool's siblings use one). Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.
- Run under `env_clear` with only its own directory on `PATH`, a script stand-in has no coreutils: it reads stdin with the shell's `read`, or the test adds `/bin`.
- That stand-in, a temp directory, and the clock and seed passed in are the only fakes; a package of your own runs as it is.
- A stand-in is as awkward as the real system where the tool depends on it: unique ids, pages, an order its docs do not promise. What the tool relies on (an order, a filter) it does itself in a pure package, and the stand-in serves out of order to prove it.
- A stand-in for a metered system (a budget of requests an hour or a day, reads, writes, money) carries a table of what each call costs, measured on the real system, in one place the tests and the docs both read, and sums what each run spends. Each command's test asserts what it spent beside the calls it made, and a test writes the repo's `docs/budget.md` (command, calls, each cost) and fails when the file differs, so the gate fails a change that spends more without the table saying so. A batch call the real system offers is used, and its row shows it.

#### Fixtures

- A fixture that is itself a project of the build tool stands alone, its dependencies locked, and runs from a copy under the system's temp dir, its build output there too: in the source tree it joins the enclosing project and leaves build output, and under the build directory a walker honouring `.gitignore` never sees it.
- A fixture git repo inside the source tree finds the enclosing repo and the user's config: its test sets `GIT_CEILING_DIRECTORIES` to the fixture's parent, `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`.

#### Red, green, refactor

- One behaviour per cycle, a tracer bullet: one failing test at one seam, the least code that passes it, then the next. Tests written all ahead test a shape you imagined.
- Red is seen, not assumed: run it and read it fail on its own assertion, not on a compile error or a missing stand-in. Where the test or check already exists, break the code or its input once (a constant, a format width, a scratch copy of a file it reads) and watch that one go red, naming what you broke. In a pure package the red may be a refinement the prover refuses ([the prover](help:flux)).
- Refactor only on green, with the tests as they are; the gate runs after.

#### In Rust

- The real binary is the one cargo built for the test, at `env!("CARGO_BIN_EXE_<name>")`, run with std's `Command`.
- A property test is a `proptest`.
- A stand-in is a cargo example of the tool's own.
- A fixture that is itself a cargo project carries its own empty `[workspace]` table and committed `Cargo.lock`, and runs from a copy under `std::env::temp_dir()`, its target dir there too: under `target/` a walker never sees it.
- In a pure crate the red may be a refinement Flux refuses.

### `agent-cli help diagnose`

When a tool is reported broken, build the loop before any theory: one command that goes red on the symptom.

- First one command, already run, that goes red on the symptom as reported (its JSON key, its exit code, a stand-in's recorded call), the same each run, in seconds, unattended: a failing test, the binary on a fixture input, a property test, or `git bisect run` when it once worked. Reading source for a cause before that command exists is the failure the loop prevents.
- A failure that comes and goes: pin the clock and seed passed in, loop it, run it in parallel, until it goes red often enough to chase. With no loop after trying, say so, naming what you tried.
- Minimise: cut the input, the flags and the stand-in's state one at a time, rerunning the loop after each cut, until every part left is needed for red; for a property, its test's shrinking does it.
- Rank three to five causes, each with what it predicts, and test them in order, one change at a time. A probe writes to stderr under one tag, never to stdout, whose one JSON object it would break.
- The minimised repro becomes the regression test at the seam where the bug happens, red before the fix and green after; then the first loop runs again. Where no seam reaches it, that is the finding: the change says so, never a test faked nearby.
- Done when the first loop is green, the regression test is in, a search for the probe's tag finds nothing, and the change names the cause found.

#### In Rust

- A property test is a `proptest`, and its shrinking minimises a property's input.

### `agent-cli help gate`

One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs the formatter's check, the prover ([the prover](help:flux)), the language's checks with every warning an error, for a released tool the release's check, which builds the all-in-one build for each platform it ships, then the fits: `docfit check`, `truefit check`, `truefit model` once `truefit.toml` declares a model (before that it refuses: no model) where the host has no promotion stage (below), and `slimfit check`, which runs the tests and holds them to its baseline; and, where the test runner leaves them out, the documentation's examples, as a step of their own. It trusts nobody's `PATH`.

- `truefit check` is truefit's one step in the gate, in place of `truefit contract` and `truefit promise`, never beside them: every tie truefit judges without the real system, in one run (`truefit check --help`). A stand-in goes in `tests/standins/` (or a member package's `tests/standins/`), where truefit looks unasked; one kept elsewhere is found once `truefit.toml`'s `[contract] standins` names its directory. A stand-in found that no `[[standin]]` declares, or a promise of the decisions no test keeps, fails the gate; a new tool with neither passes. What needs the real system (a real program's run, a model, a simulation) is never this step's: `truefit next --all` names what it owes, at idle. The command `[promises] tests` runs fails when the suite does not build: a pipe whose last command is the filter (`sed`) hides that failure behind an empty list. The gate refuses a truefit older than the first release with `check`, naming the upgrade, and never runs an older step in its place; a CI that installs the fits from a pinned tap commit moves that commit.
- A model of the design (TLA+, with a kill or a crash as an action of its own, and the accept and reject traces that back it) is truefit's to say how to write: `truefit --help`, its models and their worked example. It is checked by `truefit model`, which reruns its committed traces too. Where the host has a promotion stage, the script `factorium.toml`'s `[gate] slow` names, `truefit model` runs there and not in `gate.sh`: it takes minutes and guards the base, not each landing; with no `[gate] slow` naming a script, or no `factorium.toml`, `gate.sh` runs it: the skeleton's `gate.sh` reads both files as it runs and runs `truefit model` where `truefit.toml` declares a `[[model]]` and no such script does, so it is never edited for it. Its record, `.truefit/models/*.json`, is rewritten by each run, so `[gate] regenerated` lists it, wherever it runs; a repo whose gate runs `truefit sim` lists `.truefit/sim.reached.json` beside it (`truefit --help`, "Its files"). A declared model that neither stage runs, or a record `regenerated` leaves out, is drift, `model` ([alignment](help:alignment)).
- The prover runs alone, before the tests: beside them it shares the cores, and its time measures them.
- The prover runs with the same flags by hand as in the gate, so a run by hand checks what the gate checks: a solver query past its time limit fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.
- Where a host runs the gate under a time limit (factorium's `fast_limit`), the limit is about twice what the gate takes cold, and never under 600 seconds: twice a gate of a few seconds is a limit one slow download breaks. Cold is every build directory empty, the prover's too, and the package cache filled: a download times the network, and the floor leaves it room. The run is timed the way that host times a gate (under `factorium worker exclusive`) at the load its gates run at; the load and the times measured are written beside it, the load with its unit: factorium's `load` is the load average in % of the cores, `uptime`'s the bare average, so 27 on 18 cores is factorium's 150. The limit also covers, with room to spare, the slowest gate of the checkout's recent landings, where it has any (`factorium issue show <checkout> <n> --steps`, `ran_ms` of each of `landings`' `gates`): one cold run can be faster than an ordinary landing. A limit timed on a quiet host is outgrown once gates run side by side: every step grows with the load.

#### In Rust

`gate.sh` runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, for a tool released for more than macOS `packaging/release.sh check`, which compiles the all-in-one build for Linux and Windows on the release's toolchain ([release](help:release)), then the fits, `truefit check` after a check that `truefit --version` is 0.1.44 or newer, `slimfit check` running the tests with `cargo nextest run`, then `cargo test --doc --workspace`, the doctests, which nextest does not run. It runs on the nightly the installed flux-toolchain names ([the prover](help:flux)), and `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`: a solver query's limit is twenty seconds. A cold run has no `target/` and none of the workspace's directory under `~/.cargo/targets`, where `cargo flux` builds.

That directory, `$CARGO_HOME/targets/<name>-<hash>`, is named by the workspace, not its path, so every tree of the repo on the host shares it; and Flux's cargo ignores `CARGO_TARGET_DIR` and `build.build-dir`. Never empty it to time a run: a build in another tree reads it. Time the gate cold from a tree with no `target/` and a `CARGO_HOME` of the run's own, which moves that directory into it and leaves the shared one as it was. That `CARGO_HOME` links `~/.cargo`'s `registry` and `git`, so no crate is downloaded, and not its `bin`: cargo looks for a subcommand in `$CARGO_HOME/bin` before the `PATH`, where an older `cargo-flux` in `~/.cargo/bin` would come before the tap's, which `verify.sh` puts first:

```sh
home=$(mktemp -d) && ln -s ~/.cargo/registry ~/.cargo/git "$home"/
factorium worker exclusive -- env CARGO_HOME="$home" ./gate.sh
rm -rf "$home"
```

A gate made by hand runs `truefit check` behind the same check, these lines, filled as the skeleton's gate has them; `agent-cli doctor` asks a gate that runs truefit for `truefit check`, not for these lines, since an older truefit fails `truefit check` anyway, only less plainly; but where the lines are there, a floor older than 0.1.44 is a finding of `doctor`, whose fix is to paste them again, so a raised floor reaches a gate made by hand as `upgrade` brings it to the skeleton's:

```sh
truefit_said=$(truefit --version 2>&1) || truefit_said="no truefit: $truefit_said"
truefit_has=$(printf '%s\n' "$truefit_said" | sed -n 's/^truefit \([0-9]*\.[0-9]*\.[0-9]*\).*/\1/p')
if [ "$(printf '%s\n' 0.1.44 "$truefit_has" | sort -t. -k1,1n -k2,2n -k3,3n | sed -n 1p)" != 0.1.44 ]; then
    echo "gate: \`truefit check\` needs truefit 0.1.44 or newer, and this is: $truefit_said. Upgrade it: brew upgrade sunfmin/tap/truefit (or brew install sunfmin/tap/truefit); a CI that installs it from a pinned tap commit (TAP_REV in .github/workflows/gate.yml) moves that commit to one that has it." >&2
    exit 1
fi
truefit check
```

`truefit.toml`'s `[promises] tests`, as the skeleton writes it, assigns nextest's list to a variable before `sed` reads it, so a suite that does not build fails it.

`fast_limit` in `factorium.toml`, its measurement beside it:

```toml
# About twice what `./gate.sh` took cold under `factorium worker exclusive`:
# 301s at a load of 150% to 230% of the 18 cores (factorium's `load`). The
# slowest green gate of the last 26 landings took 349s.
fast_limit = 600
```

### `agent-cli help hand-in`

Handing a change in: the checks of what it touched, the scripts, README, dependencies and lock file it carries.

#### Green gate

The repo's `gate.sh` defines "may land" ([gate](help:gate)). Where you run it, run it whole. Where the process that runs you runs it on the landing (factorium does), run the checks of what the change touched: the formatter's check, the language's checks with every warning an error, the tests of each package touched, its documentation's examples among them, and `docfit check`.

#### What the change carries

- A script it adds is committed executable (`100755` in `git ls-files -s`).
- The README says how to install the tool and sends the reader to `--help` for the rest. A change to an install line or a requirement changes the README with it.
- A dependency it adds is named in the hand-in with its version, its licence and why no package already in the lock file does the work.
- The lock file is the whole workspace's: commit it with the change that moves it, even where the change is to one package. On a merge conflict only in it, take the base's whole and let the build tool add only what your packages need; never resolve every package again, which moves versions the change has nothing to do with.

#### In Rust

- Read the gate's toolchain from `gate.sh`. Where it sets `RUSTUP_TOOLCHAIN`, as a skeleton's does to `$(./verify.sh --toolchain)`, export the same value. Where it sets none, run `unset RUSTUP_TOOLCHAIN`: the repo's `rust-toolchain.toml` names it, and `./verify.sh --toolchain` prints only Flux's.
- The checks, on that toolchain: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; for each crate touched, `cargo nextest run -p <crate>` and, where it has a library, its doctests, `cargo test --doc -p <crate>`; `docfit check`.
- The lock file is `Cargo.lock`. After taking the base's, `cargo metadata --offline --format-version 1 >/dev/null` adds only your crates' entries; `cargo generate-lockfile` resolves every package again.

### `agent-cli help release`

A release is a pushed version tag: `packaging/release.sh` builds all five platforms on a Mac, and the tap's release workflow signs and publishes the macOS binary.

- A release ships the all-in-one build: every capability the tool chose, local, server and client in one binary ([serve](help:serve)). `release.sh` builds and checks every platform with `-p <name> --all-features`, never the default features, which are `local` alone; for a tool with `serve`, it refuses the universal binary unless its `--help` lists `<name> serve`, as it checks `--version`, and `release.sh serves <file>` runs that check alone.
- Pushing tag `v<version>` marks a release. `release.sh` stamps its version into the binary as it builds, in the variable `<NAME>_RELEASE` (`MY_TOOL_RELEASE` for `my-tool`), which `--version` then says; `Cargo.toml` is not edited.
- `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms on stable: the macOS universal binary (arm64 and x86_64) natively, Linux (arm64, x86_64; musl) with `cargo-zigbuild`, Windows (x86_64; msvc) with `cargo-xwin`. It refuses before building when a tool or target is missing, and names the line that installs it. It signs nothing and needs no secret.
- A tool whose `release.sh` is its own runs cargo-xwin with a cache of its own tree, as the skeleton's `xwin()` does: `XWIN_CACHE_DIR` set to the tree's `target/cargo-xwin`, xcrun's clang first on `PATH`. cargo-xwin's clang-cl is a link in its cache to the first clang on the caller's `PATH`, so in the cache every tree shares one run whose `PATH` finds a clang that fails as clang-cl (mise's shim) breaks every tree's Windows C; `agent-cli doctor` names each run of `cargo xwin` outside a function that sets `XWIN_CACHE_DIR`, spelled so or composed from a variable the script assigns it to (`b="xwin build"`, then `cargo $b`) or from a function that echoes it (`cargo $(builder …)`). It does not read a run composed any other way, as through `cargo "$@"` or a variable set from another: look for those yourself.
- The macOS universal binary is signed, notarized and published only by `sunfmin/homebrew-tap`'s release workflow. The repo publishes the Linux and Windows archives unsigned beside it: Linux in the same Homebrew formula, Windows through `sunfmin/scoop-bucket`.
- A release's tests run on the Mac, in `release.sh`.
- `packaging/release.sh check` runs `cargo check -p <name> --all-features --locked`, the all-in-one build the cut compiles, for each platform built besides macOS, on the release's pinned toolchain, which it installs with those targets. Nothing links, but of the cut's tools it needs zig, Linux's C compiler for a crate that builds C, and `cargo-xwin`, Windows' check, and nothing else, refusing with the line that installs either one it lacks. The gate of a released tool runs it ([gate](help:gate)), so code that compiles only for macOS, such as `std::os::unix` unguarded by `#[cfg(unix)]`, fails before it lands, not at the cut. `release.sh` is the one home of the platforms and the toolchain.
- A tool that releases the macOS universal binary alone declares `release = "macos"` in its `agent-cli.toml`, where `true` is all five platforms and `false` is no release. `check` then has no platform to compile, so `agent-cli doctor` asks neither for that mode nor for a gate that runs it; it still asks for `packaging/release.sh`, its `build`, and `serves` with `serve`. The tool keeps a `release.sh` and a `gate.sh` of its own: the skeleton's build and check all five whatever `release` says.
- Before packaging, check every binary's arch, and that `--version` says the release for each one the Mac can run.
- **What the installers say of the tool**: the binary crate's `Cargo.toml` `description` is the formula's `desc` and the Scoop manifest's `description`, the one sentence `brew` shows beside the name. It says what the tool does for an agent, in English: at most 80 characters (Homebrew's `MAX_DESC_LENGTH`), not starting with the tool's name, which `brew` already shows, without how it is built (`binary`, `parses a command`), and with no period at its end. `release.sh` refuses to build, cut or dry-run a release whose `desc` breaks one of these, naming each rule broken, before anything is built. A tool `agent-cli new` made keeps it in `agent-cli.toml`'s `desc`, its one home, which `new --desc` writes and the skeleton copies into the binary's `Cargo.toml`, unless that `Cargo.toml` is its own (below).
- **A tool made for agents** is one whose repository holds its skill, `skills/<name>/SKILL.md`. Its formula says so as the first lines inside its class: `# audience: agent`, then `# agent-when: <text>`, the skill's `description` on one line, the skill its one home; a tool without the skill gets neither line. `release.sh` refuses a release whose skill's `description` does not begin with `Use when`: that sentence is when an agent should reach for the tool, which the 80 characters of `desc` cannot hold. `new --when` writes it.
- `packaging/release.sh dry-run <vX.Y.Z>` runs those checks and prints the formula it would write, the Linux archives' sha256 left as `@SHA256@`, building, fetching and publishing nothing: what to run after changing either sentence.
- **A tool made before these checks adopts them** this way. A tool `agent-cli new` made: add `desc = "<what it does for an agent>"` to `agent-cli.toml` under `name`, run `agent-cli upgrade`, which brings the `release.sh` that checks and copies the `desc` into the binary's `Cargo.toml`, and give its skill a `description` that begins `Use when`. One whose binary's `Cargo.toml` is its own, without the skeleton's header, writes the `description` there, its one home, and records no `desc` in `agent-cli.toml`: `release.sh` reads the `Cargo.toml`, and nothing reads a `desc` beside it; `agent-cli upgrade` still brings the `release.sh`. A tool whose `release.sh` is its own writes the same checks and lines into it, or takes the skeleton's; until its `release.sh` names `# agent-when:` and `Use when`, `agent-cli doctor` answers a `release` finding for it. A tool that took the skeleton's shows it adopted when `packaging/release.sh dry-run v0.0.0` passes and shows the formula's first lines; one whose `release.sh` is its own, when the mode of its own that prints the formula without publishing does, and `doctor` answers no `release` finding.
- Install is one line per platform:
  - macOS, Linux: `brew install <owner>/tap/<name>`
  - Windows: `scoop bucket add <owner> https://github.com/<owner>/scoop-bucket`, then `scoop install <name>`
- The Homebrew formula and the Scoop manifest are both generated from the built archives (url, hash, version), never written by hand, and pushed to the tap and the bucket; the tap's release workflow fills in the macOS binary's url and hash once it has signed it.
- Each says the same three things in its own words: the CLIs the tool runs (`depends_on` / `depends`), what the installer cannot install (`caveats` / `notes`), and a check that `--version` is the release (`test do`; for Scoop, in `release.sh` before packaging).

#### What a cut does

A cut is two modes of `packaging/release.sh`, run one after the other in one tree: `prepare <vX.Y.Z>`, steps 1 to 3 below, is all that uses the host; `publish <vX.Y.Z>`, steps 4 to 7, builds nothing and waits for the tap. `agent-cli new` writes them; a tool whose `release.sh` is its own writes two modes that do the same, leaving out Linux, Windows and Scoop where it releases macOS alone. `cut <vX.Y.Z>` runs both, for a release by hand and for a `factorium.toml` from before the two.

The split is asked only of a cut that waits for a run on GitHub, the tap's or any other. A cut that dispatches no run and waits for none, as one that uploads its archives and pushes its formula itself, stays one mode, `cut`, run as `[cut]`'s step with no `wait`: it has no wait to move off the heavy queue. Once it waits for a run, it splits.

To give a tool its first `cut`, or a `release.sh` of its own a mode it lacks, take the code from the skeleton this agent-cli holds, not from a repository of agent-cli or of a sibling: write one in a scratch directory ("To read the skeleton" in `agent-cli new --help`), where `packaging/release.sh` is agent-cli's own, its modes the arms of the `case` at its end, and `factorium.toml` holds `[gate]`, `[cut]` and `[idle]` as a released tool has them.

To change a `release.sh` headed as the skeleton's, delete the header line first: the file is then the tool's own, `agent-cli upgrade` never writes it again and answers what the skeleton changes in it as a finding. Edited under the line, it is a finding of `agent-cli doctor`, `edited` ([alignment](help:alignment)). A change every tool needs is agent-cli's: file it there, and keep the header.

factorium runs them from `factorium.toml`'s `[cut]`, in a tree at the base's tip:

```toml
steps = ["packaging/release.sh prepare $FACTORIUM_VERSION"]
wait = "packaging/release.sh publish $FACTORIUM_VERSION"
```

A step holds the host's heavy queue and is ended by its hold bound, so a cut that waits for GitHub in one holds up everything queued behind it and may be ended before its own limit; `wait` is in no queue, and only its limit ends it. A factorium from before the key refuses the whole `factorium.toml`: write `wait` once `factorium help factorium-toml` names it on every host that cuts the tool. To move a tool there: one whose `release.sh` is headed as the skeleton's has the modes from `agent-cli upgrade`, which answers the two lines above as the `diff` of its `factorium.toml`; one whose `release.sh` is its own, and whose cut waits for a run, splits its `cut` first. `[cut]`'s keys, where the version comes from and who tags it are in `factorium help factorium-toml`.

In order, the first failure ending the cut:

1. Refuse when the `desc` or the skill's `description` breaks a rule above, naming each, then when this Mac lacks a tool the build needs, naming the line that installs it.
2. Run `build` at the version, every platform built and checked as above: a tag goes out only on a commit that builds.
3. Put the Linux and Windows archives on the tap's release `<name>-v<version>`, made if it is not there, replacing archives of the same name, and published if it is there as a draft (a `gh release create` that failed uploading leaves one, and a draft's archives have no public URL). Then download each archive back from the release's public URL: one that does not download, or is not the archive built, fails the cut, naming the URL. This comes before the tap's run, whose `build` downloads Linux's from there to write the formula.
4. Push the tag to origin, on `HEAD`: the tap's run checks the tool out at it. A tag origin already has on another commit fails the cut.
5. Run the tap's workflow on the tag, `gh workflow run release.yml -R sunfmin/homebrew-tap -f repo=<name> -f tag=<vX.Y.Z>`, and wait for that run: the newest one titled `<name> <vX.Y.Z>`, and not the one that was newest before the dispatch. A run that lacked a runner, one that ended in failure with a job GitHub gave no runner, which so ran no step, and no job that ran and failed, is dispatched again on the same tag and archives, whole, as long as the limit leaves time: often the macOS job alone lacks one, beside jobs that ran green or were skipped. Any other run that ends in anything but success fails the cut at once: one with a job that ran and failed, one cancelled, one with no job. Of every run that ends red the cut prints its jobs' annotations, the only reason there is for a job that never ran, and of one that fails the cut its failed log. A cut that gives up only because GitHub gave no runner exits 75 ("Exit 75", below); every other failure exits 1.
6. Check what the tap published: its formula says the version, the macOS archive the formula names downloads at the formula's sha256, and the binary in it is universal with a valid Developer ID Application signature (`release.sh signed <file>` runs that last check alone).
7. Push the Scoop manifest to the bucket.

- **The wait is bounded**: `RELEASE_WAIT_LIMIT` seconds, counted from the start of `publish`, so every run dispatched again is in it and the builds are not (`cut` counts from its own start, the builds in it). A run still queued is waited for until then: GitHub has given a runner after 973 seconds, and gives up by itself, at 900 or later. The default, 2400, holds two runs that lacked a runner and a green one, and in `cut` builds of 200 seconds. `[cut]`'s `limit`, which bounds the step and the wait each from its own start, must be longer, with room for steps 6 and 7: the cut then gives up by itself and undoes what it did, before factorium ends it.
- **Exit 75** (`EX_TEMPFAIL`) tells factorium that nothing is wrong with the repo and the release host had no room: it cuts again by itself, after 15, 30, then every 60 minutes, and says nothing until its setting `cut_room_bound`, a day by default. `publish`, and `cut`, exit so in three cases, all with the limit up: the last run lacked a runner, as step 5 says it; the run still going has a job that waits for a runner, and every job that had one is green; or a run before it lacked a runner, which took the time the run still going needed, and no job of that one has failed or was cancelled. The run is cancelled and the tag taken away first, as below. A tool whose `release.sh` is its own and waits for a run on GitHub does the same. Nothing else may exit 75, since it hides the failure for that bound: not a run with a job that ran and failed, or, with no run before it that lacked a runner, one whose jobs all have theirs at the limit; not one a person cancelled, one with no job, one that waits for an approval or for another run, or one whose jobs could not be read; not a dispatch that failed or whose run never appeared; not a build, an upload, a signature, a formula or a manifest that is wrong. A run that lacked a runner earlier excuses none of the rest.
- **A cut that ends early undoes**, in this order: it cancels the run it last dispatched, if that has not completed (also one GitHub made though `gh workflow run` failed), then takes away the tag it pushed, so no run is left building a tag that is gone. The archives on the tap's release stay; the cut run again replaces them.
- **A `publish` ended by TERM** has 2 seconds before factorium kills it, its limit up or its daemon stopping: too short to cancel a run and then take its tag away. While the run it last dispatched goes on, or once it is green, it leaves both the run and the tag, and factorium waits for the version the tag names, installing it once the tap's formula has it; steps 6 and 7 are then not done, so the bucket keeps the version before until the next cut. With no such run, none dispatched yet or the last one red, nothing would publish the tag, and it takes the tag away: the version is cut again. A dispatch GitHub has not answered yet counts as none: 2 seconds do not hold a look for its run. A `release.sh` of the tool's own does the same: never the one left without the other.
- **A cut that succeeds takes away the tag it pushed too**: factorium tags `HEAD` after the cut, and fails on a tag origin already has.
- **`gh` must be allowed** to push the tool's tags, upload to the tap's releases, run the tap's workflow and push to the bucket. This Mac holds no signing secret: the tap's are the only copies.

### `agent-cli help words`

Terms go in `GLOSSARY.md` and decisions in `docs/adr/`: see the skill `domain-modeling`.

Each document is registered in `docfit.toml` under its kind, which says how `docfit check` holds it (`docfit check --help`): the generator's `new` has `docfit init` register the README as `readme` and the tool's skill as `skill`; a decision record is `adr` and `GLOSSARY.md` is `glossary`. Markdown compiled into the tool, as its help, is code, not a document: list it under `ignore` in `docfit.toml`.

Module and interface comments: see the skill `comments-first`.

### `agent-cli help checklist`

Check each of these before a tool ships.

- [ ] No pure package does I/O; the prover proves every function of each, none exempted
- [ ] Each pure package refines the tool's own decisions, each refinement seen to refuse a broken body, past the trip-ups [the prover](help:flux) names
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] The help library's `check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] Running a write's `undo` restores the world as it was before the write, and no `undo` line carries a secret value
- [ ] Every command is a `Request` answered by `handle`; run locally and through `serve`, it answers the same JSON and exit code
- [ ] Each command's help says which machine it reads, and, with `jobs` or `stream`, whether it is a job or a stream
- [ ] The generator's `doctor` finds no drift, or each departure is declared in the tool file
- [ ] The release build, at the tag's commit, builds each platform the tool ships, and the release publishes them
- [ ] The installed `--version` equals the tag

#### In Rust

- [ ] Flux says `0 trusted; 0 ignored`
- [ ] `agent_help::check` passes in a test
- [ ] `packaging/release.sh build` is the release build: run on a Mac at the tag's commit, it builds all five platforms, or macOS alone where `agent-cli.toml` says `release = "macos"`, and the tap's release workflow publishes them
