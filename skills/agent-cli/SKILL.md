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

#### Pure and effect

- A crate is pure or it is not: no crate is mostly pure. When a change would put I/O in a pure crate, the effect crate reads it and passes what it read in as an argument.
- A bound is a type whose only constructor checks it (a key's length, a value's size, a version from 1); every later function takes the type, so nothing out of bounds gets past the edge.
- When a format is small (a file format, a number kind), own its reader in a pure crate rather than depend on a crate Flux cannot check, and record why in a decision. Refuse past a fixed width (`too_large`) rather than add a big-number dependency or wrap.
- A reader the effect crate feeds a chunk at a time lets it choose: whole below a threshold, streamed above, never `read_to_end` on stdin.
- The answer is written with `writeln!` on `stdout().lock()`, a broken pipe a quiet end: `println!` panics, exit 101, when the reader closes early.

#### Deep crates

- A pure crate earns its place by depth: much deciding behind few functions, where its interface is all a caller must know, refinements, call order and refusals included.
- Run the deletion test: were the crate gone, would every caller re-check what its refinements now carry? If not, it only passes through; fold it into its caller.
- When a crate's shape is in question, design it twice: sketch two unlike interfaces (the fewest functions; the effect crate's commonest call made one line) and keep the one whose refinements stay smallest while callers need nothing more.

#### Dependencies

Dependencies stay few: `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled. That module is a real seam, filled twice, by the command and by its stand-in on `PATH`, so it needs no trait: a trait or generic with one filler is indirection, not a seam.

### `agent-cli help flux`

Every function of every pure crate is checked by Flux refinement types.

A pure crate opts in with `[package.metadata.flux]`, and the gate requires every function of every such crate proved: `0 trusted; 0 ignored`. A tool that does not use Flux yet is moved onto it by a change of its own, never as a side effect of another.

#### What to refine

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- Know its edge. Flux proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value.
- The proof starts at what the effect crate reports, not at the world: refine what crosses into the pure crate, and let the effect crate refuse what does not fit.
- Let the type that knows a limit make what depends on it: an index refined by a row's width, made only by the header that has that width, needs no bounds check where it is used; a conversion that takes a value refined by its kind cannot be written across kinds.
- State a struct's rule as its invariant (an id below the next id, a version that moves up by exactly one) and let only one method change it.
- What Flux cannot say, say with `proptest`, its strategy started at the edges random input rarely reaches (a bound, a DST transition found from the zone's offsets), or a broken rule stays green.
- Write the refinement before the body that meets it, and run Flux to see it refuse the code as it stands: a refinement never seen to fail proves nothing new.

#### When a function does not verify

No exemptions. Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, never move a function out of a pure crate to escape the check, and never edit the gate or `verify.sh` to accept a non-zero count: an exempted function is unproved while the count says otherwise.

- Read the failing obligation: which refinement, at which call.
- Strengthen the precondition the caller can prove, split the function so each part states what it needs, or change the type so the bad case cannot be built.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic in loop and string code (a `-= 1` under `while x > 0` with a `?` in the body is refused): they pass with no refinement work and loosen nothing.
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write it plainly: a loop, `Map::insert`, a hand-written impl.
- A query past its timeout is split or re-stated, never given more time.

#### The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest the tap has: it brings its own `fixpoint` and `z3`, so pin and build none of them. Depend on the Flux crates at the revision `brew info sunfmin/tap/flux-toolchain` names.
- `verify.sh` reads the tap fresh and refuses a missing or older toolchain, naming the `brew` command that fixes it. A missing toolchain is never a reason to skip Flux.
- Flux's flags live in `verify.sh`, the same for a run by hand as for the gate ([gate](help:gate)).
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.

### `agent-cli help output`

Every command prints exactly one JSON object on stdout: that is the output contract.

- A failure is `{"error": "…"}` and a non-zero exit. Warnings go to stderr.
- An expected outcome is an answer with exit 0, not an error.
- An error names every fault at once, each with the line that fixes it.
- Any exception to these is named in the top-level help.

#### Refusals

- Every refusal is a variant of one enum in a pure crate, its table of refusal codes: its code is the variant's name, its help the variant's doc comment, and it carries what its fix needs.
- The answer names the fix as a key, not inside prose: `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}`. `doctor` answers `findings`, each `{"finding", "fix"}`.
- A refused command changes nothing.
- Collect every fault before answering; stop early only where past a fault nothing more can be known (a broken byte stream).
- A command whose job is to fail a hook (a `check`) may exit non-zero on its finding: give it its own exit code, distinct from refusals, keep the refusal's shape, and name it in the top-level help. Exit codes are constants, placed in help by a placeholder.

### `agent-cli help manual`

Help is the only manual, written with [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help); its crate docs say how.

A tool whose help is not on agent-help yet (a hand-written `about`, `long_about`, `after_help` or help string of its own) is moved onto it first, in a commit of its own, before the change that touches its help: agent-help from git, pinned to a commit, and every existing command's and refusal code's text moved where its fact lives.

#### Where it lives

- Help is Markdown, written as doc comments on the type that is each fact's one home: a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. It is assembled when the tool is built; nothing is copied by hand.
- The types list the facts: clap's command tree and a table's enum variants, never a link-time collection. A fact left out is a failure, never a silent gap: a variant without help does not compile, a command without text fails `check`.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree (a clashing flag, a duplicate name), which clap otherwise panics on only when a run reaches it.
- The answer is the Markdown as written: no rendering, no wrapping, no width. Write each paragraph on one line.

#### What it answers

- `--help` answers the index: the tool's own text, then each command's line under its group, then each topic's line. `<command> --help` answers that command whole, `help <topic>` that topic, `help all` the whole manual; `-h` answers what `--help` does. What belongs to no command (how to sign in, the errors' shape, a concept every command shares) is a topic.
- A command's line in the index is the first line of its text; a topic's, the first sentence of its Markdown, so a topic opens with one. The tool's own text sends the reader to `<command> --help` before a command's first run.
- The manual says: what it is, what it needs, what to run first, the commands grouped by who runs them, the rules to know first, and every departure from the output contract.
- A command's help says: when to run it, what it reads and writes, what it answers (every key, with an example object), what it may refuse, what trips you up. Who runs it is its group, declared where it is defined.
- A command's or topic's help is written as a page of its own: its sections are `##` headings, the title left to the manual, which nests them under wherever it places that help.

#### What it never does

- A number, an exit code or a code list is written once, in code, and placed in help by a placeholder. A message names a topic by its topic reference, never by its name written out.
- agent-help leaves a placeholder inside a `.constant()` value as written: substitute it yourself, and a test asserts no help text holds `{const:`.
- Help names nothing its reader cannot open: no ADR numbers, no repository paths, no internal documents. The reader has the binary and its help, nothing else.

#### Shipping it

- Every tool ships `skills/<tool>/SKILL.md`: a description of when to use it and a few lines that send the agent to `--help`, the index, nothing more.
- `agent_help::check` is the one test that keeps the manual whole: every command has text and a group, every placeholder and topic link names something, every topic opens with a sentence, none is named `all`.
- When a command changes, its help changes in the same commit.
- Test it as a stranger: from `--help` and the command's `--help` alone, could an agent that never saw the tool run it?

### `agent-cli help state`

The process holds nothing: the truth lives in the world, and each run reads it again.

- No daemon state, no cache that is the truth, no file only this tool understands.
- Every write is idempotent: run twice, same world.
- Kill it anywhere and the next run finishes the job from what it reads.

#### Writes

- A write is whole: to a temp file beside the target, flushed, renamed over it, so a kill leaves the old file or the new.
- Writes that may run at once take an exclusive lock on a file of its own (the rename replaces the target's inode); a read needs none. Without a lock, the help says to run one at a time.
- Writing what is already there changes nothing, version included, and answers `"changed": false`.
- A write answers `changed` and takes `--dry-run`, which decides from its arguments alone, reading no credential or environment, so it runs and is tested without them. A tool that only reads needs no dry run.

### `agent-cli help every-tool`

Every tool has a `doctor`, a command that changes nothing, and a stamped `--version`.

- `doctor`: reads everything, changes nothing, names the fix of each finding.
- A command that says what would happen and changes nothing.
- `--version` stamped by `build.rs`: `1.2.3` for a release, otherwise `1.2.3+<commits>.g<commit>[.dirty]`.

### `agent-cli help tests`

A tool is tested by running its real binary against stand-ins for the CLIs it runs.

Test on every change, and before anything else when something is reported broken: then the diagnosis loop comes first ([diagnose](help:diagnose)).

#### Where tests go

- A test crosses the seam a caller crosses: a pure crate's public functions, or the binary's arguments, stdout and exit code. One that reaches a private part, or breaks on a refactor that kept behaviour, tests past the interface: move it to the seam.
- Run the real binary, the one cargo built for the test at `env!("CARGO_BIN_EXE_<name>")`, with std's `Command`; assert its JSON and its exit code.
- An expected value comes from outside the code: a literal worked by hand, the spec's example, the other CLI's real output. A `proptest` states a property (a round trip, an order, a bound); one that recomputes the answer the code's way passes by construction.
- A refusal has a test asserting its fix; a write, one that runs it twice, one that kills it midway, and, where it locks, one of many processes at once.
- Where the tool can check something of its own repo (its README), the gate runs it there.

#### Stand-ins

- Stand in for each external CLI with a cargo example placed first on `PATH` (or a script, where the tool's siblings use one). Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.
- Run under `env_clear` with only its own directory on `PATH`, a script stand-in has no coreutils: it reads stdin with the shell's `read`, or the test adds `/bin`.
- That stand-in, a temp directory, and the clock and seed passed in are the only fakes; a crate of your own runs as it is.
- A stand-in is as awkward as the real system where the tool depends on it: unique ids, pages, an order its docs do not promise. What the tool relies on (an order, a filter) it does itself in a pure crate, and the stand-in serves out of order to prove it.
- A stand-in for a metered system (a budget of requests an hour or a day, reads, writes, money) carries a table of what each call costs, measured on the real system, in one place the tests and the docs both read, and sums what each run spends. Each command's test asserts what it spent beside the calls it made, and a test writes the repo's `docs/budget.md` (command, calls, each cost) and fails when the file differs, so the gate fails a change that spends more without the table saying so. A batch call the real system offers is used, and its row shows it.

#### Fixtures

- A fixture that is itself a cargo project carries its own empty `[workspace]` table and committed `Cargo.lock`, and runs from a copy under `std::env::temp_dir()`, its target dir there too: in the source tree it joins the enclosing workspace and leaves build output, and under `target/` a walker honouring `.gitignore` never sees it.
- A fixture git repo inside the source tree finds the enclosing repo and the user's config: its test sets `GIT_CEILING_DIRECTORIES` to the fixture's parent, `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`.

#### Red, green, refactor

- One behaviour per cycle, a tracer bullet: one failing test at one seam, the least code that passes it, then the next. Tests written all ahead test a shape you imagined.
- Red is seen, not assumed: run it and read it fail on its own assertion, not on a compile error or a missing stand-in. Where the test or check already exists, break the code or its input once (a constant, a format width, a scratch copy of a file it reads) and watch that one go red, naming what you broke. In a pure crate the red may be a refinement Flux refuses ([flux](help:flux)).
- Refactor only on green, with the tests as they are; the gate runs after.

### `agent-cli help diagnose`

When a tool is reported broken, build the loop before any theory: one command that goes red on the symptom.

- First one command, already run, that goes red on the symptom as reported (its JSON key, its exit code, a stand-in's recorded call), the same each run, in seconds, unattended: a failing test, the binary on a fixture input, a `proptest`, or `git bisect run` when it once worked. Reading source for a cause before that command exists is the failure the loop prevents.
- A failure that comes and goes: pin the clock and seed passed in, loop it, run it in parallel, until it goes red often enough to chase. With no loop after trying, say so, naming what you tried.
- Minimise: cut the input, the flags and the stand-in's state one at a time, rerunning the loop after each cut, until every part left is needed for red; for a property, `proptest`'s shrinking does it.
- Rank three to five causes, each with what it predicts, and test them in order, one change at a time. A probe writes to stderr under one tag, never to stdout, whose one JSON object it would break.
- The minimised repro becomes the regression test at the seam where the bug happens, red before the fix and green after; then the first loop runs again. Where no seam reaches it, that is the finding: the change says so, never a test faked nearby.
- Done when the first loop is green, the regression test is in, a search for the probe's tag finds nothing, and the change names the cause found.

### `agent-cli help gate`

One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, `cargo nextest run`. It pins its toolchain and trusts nobody's `PATH`.

- Flux runs alone, before the tests: beside them it shares the cores, and its time measures them.
- `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`, so a run by hand checks what the gate checks: a solver query past twenty seconds fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.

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
