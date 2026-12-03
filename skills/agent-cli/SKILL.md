---
# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary`.
name: agent-cli
description: How every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Use whenever the user wants to build or design a new CLI or command-line tool, whatever it does and whether or not they mention agents or Rust, wants a new subcommand, or is deciding a CLI's output, errors, help or release. Load it together with any general design skill, since it fixes the language and structure those leave open.
---

# `agent-cli`

How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.

An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool.

`agent-cli` answers only its help, in Markdown on stdout rather than as a JSON object: the one exception it makes to [the output contract](help:output). A failure is one JSON object, `{"error": "…"}`, and exit 1. Its skill is this whole manual, not a few lines sending the agent here, so an agent without the tool installed still has every rule.

## Usage

```
agent-cli
```

## Commands

### Run by the agent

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
4. **The process holds nothing.** Truth lives in the world. Read it again each run.
5. **Answer; never ask, never help yourself.** Install nothing, log nobody in, prompt for nothing. Refuse, and give the line that fixes it.
6. **The reader is literal.** It does not guess, read source, or see colour.

### `agent-cli help crates`

A tool is one cargo workspace in Rust: pure crates decide, one effect crate acts.

- **Pure crates**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. `publish = false`.
- **One effect crate**, the binary. It reads the world, asks the pure crates what to do, and does it. `main.rs` is one line calling `main(args) -> ExitCode`.

A crate is pure or it is not: no crate is mostly pure.

#### Dependencies

Dependencies stay few: `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled.

### `agent-cli help flux`

Every function of every pure crate is checked by Flux refinement types.

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- No exemptions. The gate reads Flux's summary and requires `0 trusted; 0 ignored`.
- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest the tap has: it brings its own `fixpoint` and `z3`, so pin and build none of them. `verify.sh` reads the tap fresh and refuses a missing or older one, naming the `brew` command that fixes it. Depend on the Flux crates at the revision `brew info sunfmin/tap/flux-toolchain` names.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.
- Know its edge. Flux proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value. And the proof starts at what the effect crate reports, not at the world.
- What Flux cannot say, say with `proptest`.

### `agent-cli help output`

Every command prints exactly one JSON object on stdout: that is the output contract.

- A failure is `{"error": "…"}` and a non-zero exit. Warnings go to stderr.
- An expected outcome is an answer with exit 0, not an error.
- An error names every fault at once, each with the line that fixes it.
- Any exception to these is named in the top-level help.

### `agent-cli help manual`

Help is the only manual, written with [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help); its crate docs say how.

#### Where it lives

- Help is Markdown, written as doc comments on the type that is each fact's one home: a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. It is assembled when the tool is built; nothing is copied by hand.
- The types list the facts: clap's command tree and a table's enum variants, never a link-time collection. A fact left out is a failure, never a silent gap: a variant without help does not compile, a command without text fails `check`.
- The answer is the Markdown as written: no rendering, no wrapping, no width. Write each paragraph on one line.

#### What it answers

- `--help` answers the index: the tool's own text, then each command's line under its group, then each topic's line. `<command> --help` answers that command whole, `help <topic>` that topic, `help all` the whole manual; `-h` answers what `--help` does. What belongs to no command (how to sign in, a concept every command shares) is a topic.
- A command's line in the index is the first line of its text; a topic's, the first sentence of its Markdown, so a topic opens with one. The tool's own text sends the reader to `<command> --help` before a command's first run.
- The manual says: what it is, what it needs, what to run first, the commands grouped by who runs them, the rules to know first.
- A command's help says: when to run it, what it reads and writes, what it answers (every key), what it may refuse, what trips you up. Who runs it is its group, declared where it is defined.
- A command's or topic's help is written as a page of its own: its sections are `##` headings, the title left to the manual, which nests them under wherever it places that help.

#### What it never does

- A number or a code list is written once, in code, and placed in help by a placeholder. A message names a topic by its topic reference, never by its name written out.
- Help names nothing its reader cannot open: no ADR numbers, no repository paths, no internal documents. The reader has the binary and its help, nothing else.

#### Shipping it

- The shipped SKILL.md is a few lines that send the agent to `--help`, the index.
- `agent_help::check` is the one test that keeps the manual whole: every command has text and a group, every placeholder and topic link names something, every topic opens with a sentence, none is named `all`.

### `agent-cli help state`

The process holds nothing: the truth lives in the world, and each run reads it again.

- No daemon state, no cache that is the truth, no file only this tool understands.
- Every write is idempotent: run twice, same world.
- Kill it anywhere and the next run finishes the job from what it reads.

### `agent-cli help every-tool`

Every tool has a `doctor`, a command that changes nothing, and a stamped `--version`.

- `doctor`: reads everything, changes nothing, names the fix of each finding.
- A command that says what would happen and changes nothing.
- `--version` stamped by `build.rs`: `1.2.3` for a release, otherwise `1.2.3+<commits>.g<commit>[.dirty]`.

### `agent-cli help tests`

A tool is tested by running its real binary against stand-ins for the CLIs it runs.

- Run the real binary; assert its JSON and exit code.
- Stand in for each external CLI with a cargo example placed first on `PATH`. Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.

### `agent-cli help gate`

One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, `cargo nextest run`. It pins its toolchain and trusts nobody's `PATH`.

- Flux runs alone, before the tests: beside them it shares the cores, and its time measures them.
- It runs with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`: a solver query past twenty seconds fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.

### `agent-cli help release`

A release is a pushed version tag: `packaging/release.sh` builds all five platforms on a Mac, and the tap's release workflow signs and publishes the macOS binary.

- Pushing tag `v<version>` marks a release. The tag must equal `Cargo.toml`'s version.
- `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms on stable: the macOS universal binary (arm64 and x86_64) natively, Linux (arm64, x86_64; musl) with `cargo-zigbuild`, Windows (x86_64; msvc) with `cargo-xwin`. It refuses before building when a tool or target is missing, and names the line that installs it. It signs nothing and needs no secret.
- The macOS universal binary is signed, notarized and published only by `sunfmin/homebrew-tap`'s release workflow. The repo publishes the Linux and Windows archives unsigned beside it: Linux in the same Homebrew formula, Windows through `sunfmin/scoop-bucket`.
- A release's tests run on the Mac, in `release.sh`.
- Before packaging, check every binary's arch, and that `--version` says the release for each one the Mac can run.
- Install is one line per platform:
  - macOS, Linux: `brew install <owner>/tap/<name>`
  - Windows: `scoop bucket add <owner> https://github.com/<owner>/scoop-bucket`, then `scoop install <name>`
- The Homebrew formula and the Scoop manifest are both generated from the built archives (url, hash, version), never written by hand, and pushed to the tap and the bucket; the tap's release workflow fills in the macOS binary's url and hash once it has signed it.
- Each says the same three things in its own words: the CLIs the tool runs (`depends_on` / `depends`), what the installer cannot install (`caveats` / `notes`), and a check that `--version` is the release (`test do`; for Scoop, in `release.sh` before packaging).

### `agent-cli help words`

Terms go in `GLOSSARY.md` and decisions in `docs/adr/`: see the skill `domain-modeling`.

Module and interface comments: see the skill `comments-first`.

### `agent-cli help checklist`

Check each of these before a tool ships.

- [ ] No pure crate does I/O; Flux says `0 trusted; 0 ignored`
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] `agent_help::check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms, and the tap's release workflow publishes them
- [ ] The installed `--version` equals the tag
