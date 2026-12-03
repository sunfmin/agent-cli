//! `agent-cli`, the effect crate: it reads its arguments, asks the manual
//! `agent_cli_rules` assembles or the skeleton `agent_cli_skeleton` plans,
//! and prints the answer or writes the files.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

// build.rs runs it to stamp the version; compiled here too, for its tests.
#[cfg_attr(not(test), allow(dead_code))]
mod version;

use agent_cli_skeleton::{Fault, File, Finding, Plan, Target};
use agent_help::Help;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};
use serde_json::{Value, json};

/// How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.
///
/// An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool. A new tool starts from `agent-cli new`: run `agent-cli new --help` first.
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
    /// Run it once per tool, before any of its code. It reads only whether `--dir` exists and what it holds, and writes the skeleton there: `crates/<name>-core`, a pure crate Flux checks, holding the `Request`, the `Answer`, an exit code bounded by its constructor and the refusal codes; `crates/<name>-service`, holding `handle`; `crates/<name>`, the binary, with one command, `doctor`, its help on agent-help pinned to the agent-cli commit this binary was built from, and a test of the real binary; `gate.sh`, `verify.sh`, and `agent-cli.toml`, recording `--with`, `--no-release` and the skeleton's version, {const:SKELETON}. Run the tool's `./gate.sh` next, then add its commands by the pattern of `doctor`, and of each capability's pattern.
    ///
    /// It answers `{"written": ["<dir>/Cargo.toml", …], "findings": [{"finding": "…", "fix": "…"}]}`: every file it wrote, and what the new tool still lacks, each with its fix. It asks nothing: every choice is an argument. With `--dry-run` it writes nothing and answers the same.
    ///
    /// It may refuse, naming every fault at once, writing nothing, and exiting 1 with `{"error": "…", "faults": [{"code": "…", "message": "…", "fix": "…"}]}`, each code one of:
    ///
    /// {table:new_refusal}
    ///
    /// `--with` writes each capability's code on agent-cli-runtime, pinned to the same commit, around a pattern to replace, each a finding naming the topic to follow: `db`, the migration steps of one table, `entry`, `db export` and a `doctor` that reads it; `serve`, `serve`, `help api` and the binary's features `local`, `serve` and `remote`, whose client build, `--no-default-features --features remote`, has no store, and a gate that runs the tests against a server from it and from the all-in-one build; `jobs`, `fill`, a job of two checkpointed steps, and `job`; `stream`, `count`, which reads stdin. A kill midway leaves `--dir` as it was: the files are written beside it, then moved there whole.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    New {
        /// The tool's name: its binary's, and its crates' prefix, such as `plans`.
        #[arg(verbatim_doc_comment)]
        name: String,
        /// Where to write it, a directory that is missing or empty; `./<name>` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<PathBuf>,
        /// The capabilities the tool chooses, comma-separated: `db`, `serve`, `jobs`, `stream`; `jobs` brings `db`.
        #[arg(
            long,
            value_name = "CAPABILITY,…",
            value_delimiter = ',',
            verbatim_doc_comment
        )]
        with: Vec<String>,
        /// Writes nothing: answers what it would write.
        #[arg(long, verbatim_doc_comment)]
        dry_run: bool,
        /// The tool is not released: `agent-cli.toml` says `release = false`, and no release is a finding.
        #[arg(long, verbatim_doc_comment)]
        no_release: bool,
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

/// The manual: this tool's commands and every rule.
fn help() -> Help {
    agent_cli_rules::manual(Cli::command())
        .table::<agent_cli_skeleton::Refusal>("new_refusal")
        .constant("SKELETON", agent_cli_skeleton::VERSION)
        .constant("MAX_NAME", agent_cli_skeleton::MAX_NAME)
}

/// What a command answers: Markdown help, or one JSON object.
enum Answer {
    Markdown(String),
    Json(Value),
}

/// Runs `agent-cli` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let help = help();
    match answer(&help, args) {
        Ok(Answer::Markdown(markdown)) => {
            print!("{markdown}");
            ExitCode::SUCCESS
        }
        Ok(Answer::Json(answer)) => {
            println!("{answer}");
            ExitCode::SUCCESS
        }
        Err(answer) => {
            println!("{answer}");
            ExitCode::FAILURE
        }
    }
}

/// What `args` asks of `help`: the answer to print, or the failure to print.
fn answer(help: &Help, args: impl IntoIterator<Item = OsString>) -> Result<Answer, Value> {
    let error = |error: String| json!({ "error": error });
    let command = help.clap().map_err(|e| error(e.to_string()))?;
    let matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        // `--version` and `-V`: `agent-cli <version>`, as build.rs stamped it.
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            return Ok(Answer::Markdown(e.to_string()));
        }
        Err(e) => return Err(error(e.to_string().trim_end().to_owned())),
    };
    let cli = Cli::from_arg_matches(&matches).map_err(|e| error(e.to_string()))?;
    let markdown = match cli.command {
        None | Some(Command::Help { topic: None }) => help.index(),
        Some(Command::Help { topic: Some(topic) }) => help.topic_help(&topic),
        Some(Command::New {
            name,
            dir,
            with,
            dry_run,
            no_release,
        }) => {
            let dir = dir.unwrap_or_else(|| PathBuf::from(&name));
            return new(&name, &dir, &with, !no_release, dry_run).map(Answer::Json);
        }
    };
    markdown
        .map(Answer::Markdown)
        .map_err(|e| error(e.to_string()))
}

/// `agent-cli new`: plans the skeleton for what is at `dir`, then writes it
/// unless `dry_run`.
fn new(
    name: &str,
    dir: &Path,
    with: &[String],
    release: bool,
    dry_run: bool,
) -> Result<Value, Value> {
    let failed = |e: io::Error| json!({ "error": format!("{}: {e}", dir.display()) });
    let target = target(dir).map_err(failed)?;
    let shown = dir.display().to_string();
    let plan = agent_cli_skeleton::plan(name, with, release, &shown, target).map_err(refused)?;
    if !dry_run {
        write(dir, &plan.files).map_err(failed)?;
    }
    Ok(written(dir, &plan))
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
fn written(dir: &Path, plan: &Plan) -> Value {
    let written: Vec<String> = plan
        .files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let findings: Vec<Value> = plan
        .findings
        .iter()
        .map(|Finding { finding, fix }| json!({ "finding": finding, "fix": fix }))
        .collect();
    json!({ "written": written, "findings": findings })
}

/// The refusal: a summary, and every fault with its fix.
fn refused(faults: Vec<Fault>) -> Value {
    let error = match faults.as_slice() {
        [fault] => fault.message.clone(),
        _ => format!("{} faults: see each one's fix", faults.len()),
    };
    let faults: Vec<Value> = faults
        .iter()
        .map(|fault| {
            json!({ "code": fault.code.code(), "message": fault.message, "fix": fault.fix })
        })
        .collect();
    json!({ "error": error, "faults": faults })
}

#[cfg(test)]
mod tests {
    /// The one test a tool needs for its manual.
    #[test]
    fn the_manual_is_whole() {
        agent_help::check(&super::help()).unwrap();
    }
}
