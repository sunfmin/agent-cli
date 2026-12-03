//! The `{{name}}` binary: it parses a command into a `Request`, carries it
//! to `handle` (in-process, the feature `local`), and prints its `Answer`
//! with the exit code the answer derives.

use std::{
    ffi::OsString,
    io::{self, Write},
    process::ExitCode,
};

use agent_help::Help;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};

// Apart from the imports above, so its place does not hang on the name.
use {{crate}}_core::{Answer, Refusal, Request};

#[cfg(not(feature = "local"))]
compile_error!("no transport: build with the feature `local`");

/// {{name}}: says what it is for in one line.
///
/// Every command prints one JSON object on stdout. A refused command prints `{"error": "…", "faults": [{"code", "message", "fix"}]}` and exits non-zero; its codes:
///
/// {table:refusal}
///
/// Run `{{name}} <command> --help` before a command's first run; start with `{{name}} doctor`.
#[derive(Parser)]
#[command(name = "{{name}}")]
#[command(verbatim_doc_comment, disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Reads everything {{name}} needs, changes nothing, and names the fix of each finding.
    ///
    /// It reads the machine `handle` runs on. It answers `{"findings": [{"finding": "…", "fix": "…"}]}`, an empty list when all is well, and exits 0 either way.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Doctor,
    /// Shows one topic of this manual, or all of it.
    ///
    /// `{{name}} help all` shows the whole manual. With no topic it answers what `{{name}} --help` does.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Help {
        /// The topic, or `all`.
        #[arg(verbatim_doc_comment)]
        topic: Option<String>,
    },
}

/// The manual: every command, and the refusal codes.
fn help() -> Help {
    Help::new(Cli::command()).table::<Refusal>("refusal")
}

/// What the binary prints: Markdown help, or one JSON answer.
enum Printed {
    Help(String),
    Answer(Answer),
}

/// Runs `{{name}}` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let (text, code) = match run(args) {
        Printed::Help(markdown) => (markdown, 0),
        Printed::Answer(answer) => (json(&answer), answer.exit_code().get()),
    };
    // A reader that closed early (a broken pipe) is a quiet end.
    let _ = write!(io::stdout().lock(), "{text}");
    ExitCode::from(code)
}

/// Parses `args` and answers them.
fn run(args: impl IntoIterator<Item = OsString>) -> Printed {
    let help = help();
    let command = match help.clap() {
        Ok(command) => command,
        Err(error) => return Printed::Answer(Answer::usage(error.to_string())),
    };
    let cli = match command
        .try_get_matches_from(args)
        .and_then(|matches| Cli::from_arg_matches(&matches))
    {
        Ok(cli) => cli,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            return Printed::Help(error.to_string());
        }
        Err(error) => {
            return Printed::Answer(Answer::usage(error.to_string().trim_end().to_owned()));
        }
    };
    let request = match cli.command {
        Command::Help { topic } => {
            let markdown = match topic {
                None => help.index(),
                Some(topic) => help.topic_help(&topic),
            };
            return match markdown {
                Ok(markdown) => Printed::Help(markdown),
                Err(error) => Printed::Answer(Answer::usage(error.to_string())),
            };
        }
        Command::Doctor => Request::Doctor,
    };
    Printed::Answer(transport(request))
}

/// Carries `request` to `handle`: in-process.
#[cfg(feature = "local")]
fn transport(request: Request) -> Answer {
    {{crate}}_service::handle(request)
}

/// `answer` as one line of JSON.
fn json(answer: &Answer) -> String {
    match serde_json::to_string(answer) {
        Ok(line) => format!("{line}\n"),
        Err(error) => format!("{{\"error\": \"{error}\"}}\n"),
    }
}

#[cfg(test)]
mod tests {
    /// The one test a tool needs for its manual.
    #[test]
    fn the_manual_is_whole() {
        agent_help::check(&super::help()).unwrap();
    }

    /// clap refuses a malformed command tree here, not when a run reaches it.
    #[test]
    fn the_command_tree_is_well_formed() {
        <super::Cli as clap::CommandFactory>::command().debug_assert();
    }
}
