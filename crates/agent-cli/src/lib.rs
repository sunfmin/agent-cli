//! `agent-cli`, the effect crate: it reads its arguments, asks the manual
//! `agent_cli_rules` assembles, and prints the answer.

use std::{ffi::OsString, process::ExitCode};

// build.rs runs it to stamp the version; compiled here too, for its tests.
#[cfg_attr(not(test), allow(dead_code))]
mod version;

use agent_help::Help;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};

/// How every command-line tool (CLI) is built here: in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect crate, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop.
///
/// An agent knows a tool by three things: its `--help`, its stdout, its exit code. Those are the interface, and every rule in this manual exists to make them trustworthy. Each topic below is one part of the rules: run `agent-cli help <topic>` for one, or `agent-cli help all` for every one, in the order to read them, before you design or change a tool.
///
/// `agent-cli` answers only its help, in Markdown on stdout rather than as a JSON object: the one exception it makes to [the output contract](help:output). A failure is one JSON object, `{"error": "…"}`, and exit 1. Its skill is this whole manual, not a few lines sending the agent here, so an agent without the tool installed still has every rule.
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
}

/// Runs `agent-cli` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let help = help();
    match answer(&help, args) {
        Ok(markdown) => {
            print!("{markdown}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("{}", serde_json::json!({ "error": error }));
            ExitCode::FAILURE
        }
    }
}

/// What `args` asks of `help`: the Markdown to print, or why it cannot.
fn answer(help: &Help, args: impl IntoIterator<Item = OsString>) -> Result<String, String> {
    let command = help.clap().map_err(|error| error.to_string())?;
    let matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        // `--version` and `-V`: `agent-cli <version>`, as build.rs stamped it.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return Ok(error.to_string());
        }
        Err(error) => return Err(error.to_string().trim_end().to_owned()),
    };
    let cli = Cli::from_arg_matches(&matches).map_err(|error| error.to_string())?;
    match cli.command {
        None | Some(Command::Help { topic: None }) => help.index(),
        Some(Command::Help { topic: Some(topic) }) => help.topic_help(&topic),
    }
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    /// The one test a tool needs for its manual.
    #[test]
    fn the_manual_is_whole() {
        agent_help::check(&super::help()).unwrap();
    }
}
