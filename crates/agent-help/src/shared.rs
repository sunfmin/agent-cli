//! The flags many tools share, each one meaning, written once: a clap
//! [`Args`] type a tool flattens in, and what [`check`](crate::check) holds
//! of every command's options.

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::{Arg, ArgAction, Args, Command};

use crate::fault::{Fault, Faults};

/// The most options of its own a command may take, positional arguments,
/// clap's `--help` and `--version`, and the global options it inherits left
/// out: past it, the command is two jobs, or asks for what it could detect.
pub const MAX_OPTIONS: usize = 9;

/// The help heading of a command's field flags, which [`MAX_OPTIONS`] does
/// not count: each takes a value and sets one field of the record the command
/// writes, such as a provider's `--auth-url <URL>`, and chooses nothing of
/// what the command does. A switch under it still counts.
///
/// ```
/// use clap::{Arg, ArgAction};
///
/// let auth_url = Arg::new("auth_url")
///     .long("auth-url")
///     .help_heading(agent_help::FIELDS)
///     .action(ArgAction::Set);
/// assert_eq!(auth_url.get_help_heading(), Some("Fields"));
/// ```
pub const FIELDS: &str = "Fields";

/// `--dry-run`: the command decides and answers as it would, and writes
/// nothing. Flatten it into a command that writes:
///
/// ```
/// use clap::Parser;
///
/// #[derive(Parser)]
/// struct Add {
///     #[command(flatten)]
///     dry_run: agent_help::DryRun,
/// }
///
/// let add = Add::try_parse_from(["add", "--dry-run"]).unwrap();
/// assert!(add.dry_run.dry_run);
/// ```
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DryRun {
    /// Writes nothing: decides as the command would, and answers what it would write.
    #[arg(id = "agent_help::dry_run", long = "dry-run", verbatim_doc_comment)]
    pub dry_run: bool,
}

/// `--db <PATH>`, global: the tool's store. Flatten it into the tool's top
/// command; the runtime's store reads the environment variable
/// ([`env_name`]) and the default.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub struct Db {
    /// The store, a SQLite file; else the environment variable `{const:DB_ENV}`, else `<name>/<name>.db` in the XDG data directory, `<name>` this tool's.
    #[arg(
        id = "agent_help::db",
        long = "db",
        global = true,
        value_name = "PATH",
        verbatim_doc_comment
    )]
    pub db: Option<PathBuf>,
}

/// `--all`: flatten it into a command that answers some by default.
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct All {
    /// Every one, not only those the command answers without it: its text says which.
    #[arg(id = "agent_help::all", long = "all", verbatim_doc_comment)]
    pub all: bool,
}

/// The table of shared flags: each one's argument and its type's name.
fn table() -> Vec<(Arg, &'static str)> {
    let types = [
        (DryRun::augment_args(Command::new("")), "DryRun"),
        (Db::augment_args(Command::new("")), "Db"),
        (All::augment_args(Command::new("")), "All"),
    ];
    let mut table = Vec::new();
    for (command, name) in types {
        for arg in command.get_arguments() {
            table.push((arg.clone(), name));
        }
    }
    table
}

/// The environment variable of tool `name` that holds `what`: `my-tool` and
/// `DB` make `MY_TOOL_DB`.
pub fn env_name(name: &str, what: &str) -> String {
    format!("{}_{what}", name.replace('-', "_").to_ascii_uppercase())
}

/// Pushes a fault for each command of `tree`, a built command tree, that
/// declares a shared flag by hand, or takes more than [`MAX_OPTIONS`]
/// options of its own, its [`FIELDS`] aside.
pub(crate) fn options(tree: &Command, faults: &mut Faults) {
    let table = table();
    walk(tree, tree.get_name(), &BTreeSet::new(), &table, faults);
}

/// [`options`] of `command`, run as `title`, whose ancestors declared the
/// global arguments `inherited`.
fn walk(
    command: &Command,
    title: &str,
    inherited: &BTreeSet<String>,
    table: &[(Arg, &'static str)],
    faults: &mut Faults,
) {
    let mut own = 0usize;
    let mut globals = inherited.clone();
    for arg in command.get_arguments() {
        let id = arg.get_id().as_str();
        let clap_s_own = matches!(
            arg.get_action(),
            ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong | ArgAction::Version
        );
        let field = arg.get_help_heading() == Some(FIELDS)
            && matches!(arg.get_action(), ArgAction::Set | ArgAction::Append);
        if clap_s_own || field || arg.is_positional() || inherited.contains(id) {
            continue;
        }
        own = own.saturating_add(1);
        if arg.is_global_set() {
            globals.insert(id.to_owned());
        }
        let shared = table
            .iter()
            .find(|(shared, _)| shared.get_long().is_some() && shared.get_long() == arg.get_long());
        if let Some((shared, name)) = shared {
            let same = shared.get_id() == arg.get_id()
                && shared.get_help().map(ToString::to_string)
                    == arg.get_help().map(ToString::to_string);
            if !same {
                faults.push(Fault::HandWrittenFlag {
                    command: title.to_owned(),
                    flag: format!("--{}", shared.get_long().unwrap_or_default()),
                    shared: name,
                });
            }
        }
    }
    if own > MAX_OPTIONS {
        faults.push(Fault::TooManyOptions {
            command: title.to_owned(),
            options: own,
            most: MAX_OPTIONS,
        });
    }
    for sub in command.get_subcommands() {
        let title = format!("{title} {}", sub.get_name());
        walk(sub, &title, &globals, table, faults);
    }
}
