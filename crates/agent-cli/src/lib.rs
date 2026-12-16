//! `agent-cli`, the effect crate: it parses its arguments into a `Request`,
//! which [`handle`] answers from the skeleton `agent_cli_skeleton` plans,
//! writing the plan's files, and prints the `Answer`; help it answers from
//! the manual `agent_cli_rules` assembles.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

// build.rs runs it to stamp the version; compiled here too, for its tests.
#[cfg_attr(not(test), allow(dead_code))]
mod version;

// What an older skeleton wrote, as cargo's clones of agent-cli hold it.
mod history;

// The programs `new` runs in the tool it wrote, one module each.
mod docfit;
mod flux;
mod git;
mod needs;
mod program;
mod rolesmith;
mod slimfit;
mod tap;
mod truefit;

use agent_cli_skeleton::{
    Asked, File, Finding, Home, Pins, Plan, Target, Tree,
    command::{Answer, Refused, Request},
    drift::Drift,
};
use agent_help::{All, DryRun, Help};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};
use serde_json::json;

/// How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.
///
/// An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool. A new tool starts from `agent-cli new`: run `agent-cli new --help` first.
///
/// What you would open agent-cli's repository for is here: moving a tool's pin, and what changed between two, [bump](help:bump); moving to a newer Flux, "When the toolchain moves" in [flux](help:flux); a file of the skeleton as it is written, such as the `release.sh` and `factorium.toml` a tool without a `cut` copies from, "To read the skeleton" in `agent-cli new --help`; the libraries' API at the commit a tool pins, "The libraries' API" in [capabilities](help:capabilities); what `doctor` reads for each rule, `agent-cli doctor --help` and [alignment](help:alignment).
///
/// `agent-cli` answers its help in Markdown on stdout rather than as a JSON object: the one exception it makes to [the output contract](help:output). Every other command answers one JSON object. A failure is one JSON object, `{"error": "…"}`, and exit 1. Its skill is this whole manual, not a few lines sending the agent here, so an agent without the tool installed still has every rule.
#[derive(Parser)]
#[command(
    name = "agent-cli",
    version = env!("AGENT_CLI_VERSION"),
    verbatim_doc_comment,
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Writes a new tool's skeleton: a cargo workspace whose `./gate.sh` is green as written.
    ///
    /// Run it once per tool, before any of its code: it is the one home of how a new tool is set up, its gate, its fits, its release and its agents' role. It reads whether `--dir` exists and what it holds, and writes the skeleton there: `crates/<name>-core`, a pure crate Flux checks, holding the `Request`, the `Answer`, an exit code bounded by its constructor and the refusal codes; `crates/<name>-service`, holding `handle`; `crates/<name>`, the binary, with one command, `doctor`, and `--version`, its help on agent-help pinned to the agent-cli commit this binary was built from, and a test of the real binary; the workspace's Flux crates pinned at the revision the installed `sunfmin/tap/flux-toolchain` was built from, which its `verify.sh` requires, or, with none installed, at this agent-cli's own; `gate.sh`, which runs `docfit check`, `truefit check`, `slimfit check` in place of the tests, the doctests, and, unless `--no-release`, `packaging/release.sh check`, the all-in-one build compiled for Linux and Windows; `verify.sh`; and, unless `--no-release`, `packaging/release.sh`, agent-cli's own, which builds the five platforms of [release](help:release) for the tool `agent-cli.toml` names. Each of these is headed `agent-cli skeleton <version>, <hash>: agent-cli upgrade rewrites this file while the hash matches the rest of it; delete this line to keep your edits.`, the hash of what it holds: `agent-cli upgrade` and `add` rewrite it while it holds that, and never once the tool deletes the line to make it its own, which is how a tool edits one.
    ///
    /// It also writes seeds, the tool's own from the start, which `upgrade` never writes: `agent-cli.toml`, recording the name, `--with`, `--no-release` and the skeleton's version, {const:SKELETON}; `.gitignore`; `factorium.toml`, whose `[gate]` runs `./gate.sh` with the fits' baselines `regenerated`, whose `[idle]` runs the fits' and `agent-cli next --all`, and, unless `--no-release`, whose `[cut]` runs `packaging/release.sh prepare` as its step and `publish` as its `wait` for the formula `sunfmin/tap/<name>`; `slimfit.toml`, with the mutants at promotion; `truefit.toml`; `README.md`, from the name and `--with`, and `skills/<name>/SKILL.md`, which sends an agent to `<name> --help`, both registered by `docfit init` under `readme` and `skill`; and `.github/workflows/gate.yml`, which runs `./gate.sh` on macOS with the fits installed from Homebrew's `sunfmin/tap` at `TAP_REV`, the commit this machine's tap is at.
    ///
    /// Then, in `--dir`, it runs: `git init` (branch `main`); `rolesmith use felix/rust-cli-coder --into claude-code`, which records the role in `rolesmith.toml` at the revision this machine's source has now; `docfit init`; `slimfit init`, which builds and measures the tool's tests; and `truefit promise`; then it stages every file, committing none. It takes no step outside the machine: no push, no repository, no factorium checkout. Run the tool's `./gate.sh` next, then add its commands by the pattern of `doctor`, and of each capability's pattern.
    ///
    /// It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…"}]}`: every file it wrote, and what the new tool still lacks, each with its fix: the drift `agent-cli doctor` would find in it, a `TAP_REV` it could not read, a Flux revision it found no installed toolchain for, each program its gate runs that this machine lacks, each fit and each tool `slimfit doctor` finds the suites of its `slimfit.toml` run, with the line that installs it, each capability's pattern, then each program that failed or is missing, with what to run by hand, and each promise truefit finds to mark. It asks nothing and installs nothing: every choice is an argument. With `--dry-run` it writes nothing to `--dir` and runs none of the programs that set the tool up, but still asks `slimfit doctor`, in a scratch repository it removes, and answers the same but for what those programs would find.
    ///
    /// It may refuse, naming every fault at once, writing nothing, and exiting 1 with `{"error": "…", "faults": [{"code": "…", "message": "…", "fix": "…"}]}`, each code one of:
    ///
    /// {table:refusal}
    ///
    /// With `--in-repo`, `--dir` is a subdirectory, missing or empty, of an existing git repository, such as a product repository's `server/`, and the tool is never released: `agent-cli.toml` records `release = false` and `in_repo = true`. What a repository has one of stays the root's: it writes no `factorium.toml`, `slimfit.toml` or `.github/workflows/gate.yml`, and runs no `git init`, `rolesmith use`, `docfit init` or `slimfit init`, since slimfit and docfit keep their configuration and baselines only at the root. Its `gate.sh` runs alone in `--dir`, with `truefit check` and `cargo nextest run --workspace` in place of `docfit check` and `slimfit check`, which the root's gate runs once for the whole repository. It runs `truefit promise` in `--dir`, stages only `--dir`'s files, writes nothing outside `--dir`, and answers as findings what the root needs: the line its `gate.sh` runs, the suite of its `slimfit.toml`, `docfit init`, the baselines its `factorium.toml` regenerates and what its `[idle]` runs, and the role in its `rolesmith.toml`.
    ///
    /// `--with` writes each capability's code on agent-cli-runtime, pinned to the same commit, around a pattern to replace, each a finding naming the topic to follow: `db`, the migration steps of one table, `entry`, `add`, a write with `--dry-run` that appends its change, `get` and `db export`, reads that answer the store's cursor, `changes`, which answers the changes after one, `--follow` a stream, and a `doctor` that reads it; `postgres`, the same on Postgres in place of SQLite, for many servers sharing one database, `--db` its connection string, its write locking the table before it reads, `tests/postgres.sh`, agent-cli's own, which finds, starts and stops a throwaway cluster, a cluster of its own for each test, `.config/nextest.toml`, capping how many of them run at once, and a gate that says once when this machine lacks the Postgres it names; `serve`, `serve`, `help api`, `help openapi` and the binary's features `local`, `serve` and `remote`, whose client build, `--no-default-features --features remote`, has no store, and a gate that runs the tests against a server from it and from the all-in-one build; `jobs`, `fill`, a job of two checkpointed steps, and `job`; `stream`, `count`, which reads stdin. A kill midway leaves `--dir` as it was: the files are written beside it, then moved there whole.
    ///
    /// To read the skeleton (how it words its `gate.sh`, `verify.sh`, `packaging/release.sh` or `factorium.toml`, how it wires a capability into `handle` and the binary, and tests it), write one in a scratch directory with only the system's programs on `PATH`: `env PATH=/usr/bin:/bin "$(command -v agent-cli)" new demo --desc "Demonstrates the skeleton" --when "Use when reading the skeleton" --dir "$(mktemp -d)/demo" --with db,serve`. It writes every file in under a second, building nothing: the fits, rolesmith and brew are not found, each a finding to ignore there, and its Flux pin is this agent-cli's own. `written` lists the files; delete the directory once read.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    New {
        /// The tool's name: its binary's, and its crates' prefix, such as `plans`.
        #[arg(verbatim_doc_comment)]
        name: String,
        /// What the tool does for an agent, the one sentence `brew` and `scoop` show: English, at most 80 characters, not starting with its name, without implementation words, no period at its end, as [release](help:release) says. `agent-cli.toml` records it as `desc`, its one home, and the binary's `Cargo.toml` copies it.
        #[arg(long, value_name = "SENTENCE", verbatim_doc_comment)]
        desc: String,
        /// When an agent should reach for the tool, beginning `Use when`: `skills/<name>/SKILL.md`'s `description`, its one home after, which the release copies into the formula.
        #[arg(long, value_name = "USE WHEN …", verbatim_doc_comment)]
        when: String,
        /// Where to write it, a directory that is missing or empty; `./<name>` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<PathBuf>,
        /// The capabilities the tool chooses, comma-separated: `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators`, `support`; `db` and `postgres` are its store, one or neither; `jobs` brings `db` unless it has `postgres`; `session`, `operators` and `support` bring `serve`, and `db` unless it has `postgres`; `support` brings `session` and `operators`.
        #[arg(
            long,
            value_name = "CAPABILITY,…",
            value_delimiter = ',',
            verbatim_doc_comment
        )]
        with: Vec<String>,
        #[command(flatten)]
        dry_run: DryRun,
        /// The tool is not released: `agent-cli.toml` says `release = false`, and it writes neither `packaging/release.sh` nor `factorium.toml`'s `[cut]`.
        #[arg(long, verbatim_doc_comment)]
        no_release: bool,
        /// `--dir` is a subdirectory of an existing git repository, such as a product repository's `server/`: it writes the tool there, never released, and answers what the repository's root needs as findings, writing nothing outside `--dir`.
        #[arg(long, verbatim_doc_comment)]
        in_repo: bool,
    },
    /// Adds one capability to a tool `agent-cli new` made: what `upgrade` does, with the capability chosen too.
    ///
    /// It reads the tool's repository at `--dir`, `.` when not given, and rewrites whole each file of the skeleton still headed as the skeleton's with what `agent-cli new --with` its capabilities and this one writes, then adds the capability to `agent-cli.toml`. A file the tool made its own is never written: each that the capability's sections change is a finding naming it, with `"diff"` beside its `finding` and `fix`, what those sections change in what `agent-cli new` writes there, a unified diff from the repository's root that `git apply` takes while the file is still as `new` wrote it but the header. `jobs` brings `db` unless the tool has `postgres`. Run again, it writes nothing more. It answers as `upgrade` does, and refuses as it does, or with `unknown_capability`, or with `two_stores` when it adds one store to a tool that has the other.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Add {
        /// The capability: `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators` or `support`.
        #[arg(verbatim_doc_comment)]
        capability: String,
        #[command(flatten)]
        at: Rewrite,
    },
    /// Brings a tool `agent-cli new` made to this agent-cli's skeleton, {const:SKELETON}, and its pins.
    ///
    /// It reads the tool's repository at `--dir`, `.` when not given; for a tool whose `agent-cli.toml` says `in_repo = true`, the subdirectory `new --in-repo` wrote, as that writes it, never the repository's root. Each file of the skeleton still headed `agent-cli skeleton <version>, <hash>: …` with the hash of what it holds, or headed so by a skeleton before 24 (`generated by agent-cli, do not edit: skeleton <version>, <hash>`), or missing, it rewrites whole as `agent-cli new` writes it now, agent-help and agent-cli-runtime pinned to the commit this binary was built from and Flux at the installed toolchain's revision, as `new` pins it, a root `Cargo.toml` giving in `[workspace.dependencies]` only what a member manifest takes (`<dep>.workspace = true`), so cargo warns of none unused: after a member takes one more that the skeleton's root can give (`schemars`), run it again; then, if it wrote any, or a file of the tool's own took what this skeleton changes there, it records the skeleton's version in `agent-cli.toml`, unless a file of the tool's own (a seed among them) still lacks what this skeleton changes there against the older one, as `"diff"` below shows it: the record keeps the older skeleton then, the diff's base, so the finding stands on the next run, the pin moved or not. A file whose rest under its header is what this skeleton writes is current whatever skeleton and hash its header names, but for the old header's words, which it rewrites, and one whose rest is what it writes at the pins the tool holds, as a pin set by hand leaves it, or what the tool's older skeleton wrote at those pins, read from the commit its `Cargo.toml` pins agent-help to back as `"diff"` below reads it, whatever skeleton that pin's own commit writes, is still the skeleton's and is rewritten at this binary's: a raise that changes nothing the tool's capabilities and pins write, such as a template of a capability it lacks, writes nothing, `agent-cli.toml` included. A file made by a skeleton before the header (1 and 2) counts as the skeleton's while it is what this skeleton writes, but the header, at the pins it holds. A file the tool made its own, and one edited under its header, is never written: each is a finding, one edited under its header always, as `doctor`'s `edited` names it, and so is a manifest of its own, unheaded, that pins agent-cli's crates to another commit, and one that pins a flux-rs.git dependency at another revision than the installed flux-toolchain was built from, which `verify.sh` requires, its fix the `rev = "…"` to write there, then `cargo update --workspace`, and each dependency a member manifest of the skeleton's takes from the workspace (`<dep>.workspace = true`) that a root `Cargo.toml` of the tool's own lacks in `[workspace.dependencies]`, its fix the line to add as the skeleton's root writes it (`schemars = "1"`), and each dependency a member manifest of the skeleton's no longer takes as this skeleton writes it that a source of the tool's own in that crate still uses (`<dep>::`, `use <dep>`), naming the manifest, the dependency and those sources, its fix to drop the uses or to make the manifest the tool's own and keep the dependency there. Each file is written beside itself, then moved over it; `agent-cli.toml` last, so a kill midway leaves a tool the next run finishes.
    ///
    /// A file of the tool's own at an older skeleton, or one edited under its header, comes with `"diff"` beside its `finding` and `fix` when this machine holds the agent-cli commit the tool's `Cargo.toml` pins agent-help to, in one of cargo's clones of agent-cli (`$CARGO_HOME/git/db/agent-cli-*`, there once the tool was built here): what this skeleton writes there against what the older skeleton's templates wrote, each as the newest commit that changed it holds it, from that commit back along its first parents, among those whose `crates/agent-cli-skeleton/src/lib.rs` names that skeleton or an older one (a pin set by hand may name a commit of a newer skeleton), for the tool's capabilities and at the pins it holds, a unified diff from the repository's root that `git apply` takes while the file is as the older skeleton wrote it but the header. A file the two write the same is then no finding. Without that commit, each such file is a finding without a diff, its fix the `agent-cli new` that writes it now. A seed `new` wrote, the tool's own from the start (`.github/workflows/gate.yml`, `README.md`, `.gitignore`, …), is never written either, `agent-cli.toml` aside: it is a finding with `"diff"` where this skeleton changed what the older one wrote there, read from that commit the same way, and no finding where the two write it the same or without that commit. A file of the tool's own that holds what `"diff"` changes, each hunk's new side somewhere in it and none of its removed lines with their context, took it: no finding. One that took it but does not hold each hunk as written, applied by hand beside context of its own or in its own words (a line worded otherwise, a command of its own in place of the skeleton's), is recorded as taking it in `agent-cli.toml`: a `[[taken]]` with `file = "<its path>"` and `skeleton = <this skeleton>`, which each such finding's `fix` names beside `git apply`, and which `upgrade` then reads as taken: no finding, and a change the tool took, as above. `add` reads none: a capability's change is taken only as written.
    ///
    /// It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…", "diff": "…"}]}`, `diff` only where it says, nothing written when the tool is current. With `--dry-run` it writes nothing and answers the same. It may refuse, writing nothing and exiting 1 with `{"error": "…", "faults": [{"code", "message", "fix"}]}`, each code one of:
    ///
    /// {table:refusal}
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Upgrade {
        #[command(flatten)]
        at: Rewrite,
    },
    /// Answers how a tool's repository has drifted from the current rules, each finding with its fix.
    ///
    /// It reads the repository at `<dir>`, `.` when not given, and writes nothing. A tool `agent-cli new` made is read from its `agent-cli.toml` and its skeleton's headers, one it made `--in-repo` (`in_repo = true`) as a subdirectory whose repository's root keeps its own factorium.toml, rolesmith.toml and the fits slimfit and docfit, none of them drift; one made by hand from its files: its `gate.sh`, its manifests, `verify.sh`, `README.md`, `skills/` and `packaging/`. Without `agent-cli.toml`, the name its `record` fix and its `skill` finding give is the tool's binary's: the first `[[bin]]`'s `name`, else the package that has `src/main.rs`, never a pure crate's (`[package.metadata.flux]`); of two or more such packages, the one whose name prefixes every pure crate's (`x` of `x-core`), and when none or several do, the fix names none and lists them. Either way it reads the sources of each pure crate, for the refinements of the tool's own, and whether each crate has `src/main.rs` or `src/lib.rs`, for how the tool splits into crates, and the sources of every crate, for where its `Request` and `handle` are. A rule the tool keeps otherwise is no finding once `agent-cli.toml` declares it, `[[departure]]` with `rule = "<code>"` and `adr = "<the decision record's path>"`, a file of the repository ([alignment](help:alignment)).
    ///
    /// It answers `{"findings": [{"rule": "…", "finding": "…", "fix": "…", "files": ["…"]}], "counts": {"<rule>": n}}`, exit 0 whatever it finds, each rule one of:
    ///
    /// {table:rule}
    ///
    /// Whether a tool `agent-cli new` made is current is its files' to say, not the skeleton `agent-cli.toml` records: a file whose rest under its header is what this skeleton writes for the tool's capabilities and pins is no `skeleton` finding, whatever skeleton and hash its header names, and no `edited` one: one whose rest is what this skeleton writes at the pins the tool holds, or what the tool's older skeleton wrote at them where this machine holds that skeleton's templates (as `upgrade --help` says), is a `skeleton` finding, fixed by `agent-cli upgrade`, never `edited` nor `pin`; a manifest headed as the skeleton's is never `pin`, its pin the skeleton's to move, and one edited under its header is `edited` alone. So a raise that changes nothing the tool has turns no tool red.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Doctor {
        /// The tool's repository; `.` when not given.
        #[arg(verbatim_doc_comment)]
        dir: Option<PathBuf>,
    },
    /// Answers the drift `agent-cli doctor` finds as tasks, in the form factorium's idle work files.
    ///
    /// It reads what `doctor` reads and writes nothing; agent-cli never files an issue itself. A task is one change that lands alone: one per finding, but the skeleton's, which one `agent-cli upgrade` clears, so they are one task. It answers `{"by": "agent-cli <version>", "task": {…} or null, "counts": {"<kind>": n}, "next": "…"}`, with `--all` `"tasks": […]` in place of `task`. A task has `kind`, `drift-<rule>`, `summary`, `files`, `evidence` (its findings), `steps` and `accept`.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Next {
        #[command(flatten)]
        all: All,
        /// The tool's repository; `.` when not given.
        #[arg(verbatim_doc_comment)]
        dir: Option<PathBuf>,
    },
    /// Shows one topic of this manual, or all of it.
    ///
    /// `agent-cli help release` shows how a tool is released; `agent-cli help all` shows every topic, in full. With no topic it answers what `agent-cli --help` does.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Help {
        /// The topic, such as `release`, or `all`.
        #[arg(verbatim_doc_comment)]
        topic: Option<String>,
    },
}

/// Where `add` and `upgrade` rewrite a tool, and whether they only say what.
#[derive(clap::Args)]
struct Rewrite {
    /// The tool's repository; `.` when not given.
    #[arg(long, value_name = "PATH", verbatim_doc_comment)]
    dir: Option<PathBuf>,
    #[command(flatten)]
    dry_run: DryRun,
}

/// The manual: this tool's commands and every rule.
fn help() -> Help {
    agent_cli_rules::manual(Cli::command())
        .table::<agent_cli_skeleton::Refusal>("refusal")
        .table::<agent_cli_skeleton::drift::Rule>("rule")
        .constant("SKELETON", agent_cli_skeleton::VERSION)
        .constant("TRUEFIT", agent_cli_skeleton::TRUEFIT)
        .constant("TRUEFIT_GUARD", agent_cli_skeleton::truefit_guard())
        .constant("MAX_NAME", agent_cli_skeleton::MAX_NAME)
        .constant("SKILL", agent_cli_skeleton::skill().trim_end())
}

/// What the binary prints: Markdown help, or a command's one JSON object.
enum Printed {
    Markdown(String),
    Answer(Answer),
}

/// Runs `agent-cli` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let printed = run(&help(), args)
        .unwrap_or_else(|error| Printed::Answer(Answer::Refused(Refused::from(error))));
    match printed {
        Printed::Markdown(markdown) => {
            print!("{markdown}");
            ExitCode::SUCCESS
        }
        Printed::Answer(answer) => {
            println!("{}", json!(answer));
            ExitCode::from(answer.exit_code())
        }
    }
}

/// What `args` asks: help, answered from `help`, or a command, parsed into
/// its `Request` and answered by [`handle`]. The error is a usage's.
fn run(help: &Help, args: impl IntoIterator<Item = OsString>) -> Result<Printed, String> {
    let command = help.clap().map_err(|e| e.to_string())?;
    let matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        // `--version` and `-V`: `agent-cli <version>`, as build.rs stamped it.
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            return Ok(Printed::Markdown(e.to_string()));
        }
        Err(e) => return Err(e.to_string().trim_end().to_owned()),
    };
    let cli = Cli::from_arg_matches(&matches).map_err(|e| e.to_string())?;
    let request = match cli.command.unwrap_or(Command::Help { topic: None }) {
        Command::Help { topic } => {
            let markdown = match topic {
                None => help.index(),
                Some(topic) => help.topic_help(&topic),
            };
            return markdown.map(Printed::Markdown).map_err(|e| e.to_string());
        }
        Command::New {
            name,
            desc,
            when,
            dir,
            with,
            dry_run: DryRun { dry_run },
            no_release,
            in_repo,
        } => Request::New {
            dir: dir.unwrap_or_else(|| PathBuf::from(&name)),
            name,
            desc,
            when,
            with,
            release: !no_release,
            in_repo,
            dry_run,
        },
        Command::Add { capability, at } => Request::Add {
            capability,
            dir: here(at.dir),
            dry_run: at.dry_run.dry_run,
        },
        Command::Upgrade { at } => Request::Upgrade {
            dir: here(at.dir),
            dry_run: at.dry_run.dry_run,
        },
        Command::Doctor { dir } => Request::Doctor { dir: here(dir) },
        Command::Next {
            all: All { all },
            dir,
        } => Request::Next {
            dir: here(dir),
            all,
        },
    };
    Ok(Printed::Answer(handle(request)))
}

/// Answers `request`: every command runs through here. It reads and writes
/// only the machine it runs on.
pub fn handle(request: Request) -> Answer {
    let answer = match request {
        Request::New {
            name,
            desc,
            when,
            dir,
            with,
            release,
            in_repo,
            dry_run,
        } => {
            let asked = Asked {
                name: &name,
                desc: &desc,
                when: &when,
            };
            new(asked, &dir, &with, release, in_repo, dry_run)
        }
        Request::Add {
            capability,
            dir,
            dry_run,
        } => align(&dir, dry_run, Some(&capability)),
        Request::Upgrade { dir, dry_run } => align(&dir, dry_run, None),
        Request::Doctor { dir } => drifts(&dir).map(Answer::doctor),
        Request::Next { dir, all } => drifts(&dir).map(|drifts| {
            let by = format!("agent-cli {}", env!("AGENT_CLI_VERSION"));
            Answer::next(by, &drifts, all)
        }),
    };
    answer.unwrap_or_else(Answer::Refused)
}

/// `agent-cli new`: plans the skeleton for what is at `dir`, in an existing
/// repository with `in_repo`, then writes it unless `dry_run`.
fn new(
    asked: Asked,
    dir: &Path,
    with: &[String],
    release: bool,
    in_repo: bool,
    dry_run: bool,
) -> Result<Answer, Refused> {
    let failed = |e: io::Error| format!("{}: {e}", dir.display());
    let target = target(dir).map_err(failed)?;
    let home = match in_repo {
        true => git::home(dir).map_err(failed)?,
        false => Home::Own,
    };
    let shown = dir.display().to_string();
    let (pins, unpinned) = flux::pins();
    let pins = Pins {
        tap: tap::rev(),
        ..pins
    };
    let mut plan = agent_cli_skeleton::plan(asked, with, release, &shown, target, &home, &pins)?;
    plan.findings.extend(unpinned);
    plan.findings.extend(needs::missing(dir, &plan.files));
    if !dry_run {
        write(dir, &plan.files).map_err(failed)?;
        plan.findings.extend(set_up(dir, &home));
    }
    Ok(written(dir, plan))
}

/// What `new` does in `dir` once the files are written: a repository of its
/// own, the role, the fits' inits, every file staged; in an existing
/// repository only truefit's, whose configuration lives in `dir`, and the
/// files staged, the rest being the root's ([`agent_cli_skeleton::plan`]
/// answers them). What each run left undone is a finding with its fix.
fn set_up(dir: &Path, home: &Home) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    if *home == Home::Own {
        if let Err(finding) = git::init(dir) {
            return vec![finding];
        }
        findings.extend(rolesmith::install(dir).err());
        // docfit registers what git tracks.
        findings.extend(git::stage(dir).err());
        findings.extend(docfit::init(dir).err());
        findings.extend(slimfit::init(dir).err());
    }
    match truefit::promises(dir) {
        Ok(promises) => findings.extend(promises),
        Err(finding) => findings.push(finding),
    }
    findings.extend(git::stage(dir).err());
    findings
}

/// The directory `dir` names, `.` when none.
fn here(dir: Option<PathBuf>) -> PathBuf {
    dir.unwrap_or_else(|| PathBuf::from("."))
}

/// A tool's repository on disk.
struct Disk<'a>(&'a Path);

impl Tree for Disk<'_> {
    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.0.join(path)).ok()
    }

    fn entries(&self, dir: &str) -> Vec<String> {
        let mut entries: Vec<String> = fs::read_dir(self.0.join(dir))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        entries.sort();
        entries
    }
}

/// A repository `doctor`, `next`, `add` and `upgrade` can read: a
/// directory.
fn repository(dir: &Path) -> Result<Disk<'_>, Refused> {
    match fs::metadata(dir) {
        Ok(metadata) if metadata.is_dir() => Ok(Disk(dir)),
        Ok(_) => Err(format!("{} is not a directory", dir.display()).into()),
        Err(e) => Err(format!("{}: {e}", dir.display()).into()),
    }
}

/// `agent-cli add` and `upgrade`: plans the tool at `dir` at this skeleton,
/// with `add` too, then writes it unless `dry_run`.
fn align(dir: &Path, dry_run: bool, add: Option<&str>) -> Result<Answer, Refused> {
    let tree = repository(dir)?;
    let (pins, unpinned) = flux::pins();
    let mut plan = agent_cli_skeleton::align::align(&tree, add, &pins, &history::Cargo::here())?;
    plan.findings.extend(unpinned);
    if !dry_run {
        for file in &plan.files {
            replace(dir, file).map_err(|e| format!("{}: {e}", dir.join(&file.path).display()))?;
        }
    }
    Ok(written(dir, plan))
}

/// Writes `file` beside its path under `dir`, then moves it there whole.
fn replace(dir: &Path, file: &File) -> io::Result<()> {
    let path = dir.join(&file.path);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut staged = path.clone().into_os_string();
    staged.push(".agent-cli-upgrade");
    let staged = PathBuf::from(staged);
    fs::write(&staged, &file.contents)?;
    if file.executable {
        executable(&staged)?;
    }
    fs::rename(&staged, &path)
}

/// The drift of the repository at `dir`, which `doctor` and `next` answer.
fn drifts(dir: &Path) -> Result<Vec<Drift>, Refused> {
    Ok(agent_cli_skeleton::drift::doctor(
        &repository(dir)?,
        &flux::pins().0,
        &history::Cargo::here(),
    ))
}

/// What is at `dir`.
fn target(dir: &Path) -> io::Result<Target> {
    match fs::metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Target::Missing),
        Err(e) => Err(e),
        Ok(metadata) if !metadata.is_dir() => Ok(Target::File),
        Ok(_) => match fs::read_dir(dir)?.next() {
            None => Ok(Target::Empty),
            Some(_) => Ok(Target::NotEmpty),
        },
    }
}

/// Writes `files` beside `dir`, then moves them there whole: a kill leaves
/// `dir` as it was, and the next run starts the files beside it again.
fn write(dir: &Path, files: &[File]) -> io::Result<()> {
    // `.` and `..` name the directory they stand for; any other path is
    // made absolute, so it has a parent to stage beside.
    let dir = match dir.file_name() {
        Some(_) => std::path::absolute(dir)?,
        None => fs::canonicalize(dir)?,
    };
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let staging = dir
        .parent()
        .unwrap_or(&dir)
        .join(format!(".{name}.agent-cli-new"));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    for file in files {
        let path = staging.join(&file.path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&path, &file.contents)?;
        if file.executable {
            executable(&path)?;
        }
    }
    // An empty `dir` is replaced; a missing one is made.
    fs::rename(&staging, &dir)
}

/// Makes `path` executable by everyone who can read it.
#[cfg(unix)]
fn executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// Windows has no executable bit: a script runs by its interpreter.
#[cfg(not(unix))]
fn executable(_: &Path) -> io::Result<()> {
    Ok(())
}

/// The answer: each file at its path under `dir`, and each finding.
fn written(dir: &Path, plan: Plan) -> Answer {
    let path = |file: &File| dir.join(&file.path).display().to_string();
    Answer::Written {
        written: plan.files.iter().map(path).collect(),
        findings: plan.findings,
    }
}

#[cfg(test)]
mod tests {
    /// The one test a tool needs for its manual.
    #[test]
    fn the_manual_is_whole() {
        agent_help::check(&super::help()).unwrap();
    }
}
