//! The flags many tools share, each one meaning, written once: a clap
//! [`Args`] type a tool flattens in, and what [`check`](crate::check) holds
//! of every command's options.

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::builder::PathBufValueParser;
use clap::{Arg, ArgAction, ArgMatches, Args, Command, FromArgMatches};

use crate::fault::{Fault, Faults};

/// The most options of its own a command may take, positional arguments,
/// clap's `--help` and `--version`, and the global options it inherits left
/// out: past it, the command is two jobs, or asks for what it could detect.
pub const MAX_OPTIONS: usize = 9;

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DryRun {
    /// Whether `--dry-run` was given.
    pub dry_run: bool,
}

/// `--db <PATH>`, global: the tool's store, a SQLite file, else the
/// environment variable `<NAME>_DB` ([`env_name`]), else the XDG data
/// directory's `<name>/<name>.db`. Flatten it into the tool's top command;
/// the runtime's store reads the environment variable and the default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Db {
    /// The path `--db` gave.
    pub db: Option<PathBuf>,
}

/// `--all`: every one, not only those the command answers without it.
/// Flatten it into a command that answers some by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct All {
    /// Whether `--all` was given.
    pub all: bool,
}

/// A shared flag: its one argument, whose id no field of a tool's own has.
trait Shared {
    /// What [`check`](crate::check) names it by, `agent_help::<NAME>`.
    const NAME: &'static str;
    fn arg() -> Arg;
}

impl Shared for DryRun {
    const NAME: &'static str = "DryRun";
    fn arg() -> Arg {
        Arg::new("agent_help::dry_run")
            .long("dry-run")
            .action(ArgAction::SetTrue)
            .help("Writes nothing: decides as the command would, and answers what it would write.")
    }
}

impl Shared for Db {
    const NAME: &'static str = "Db";
    fn arg() -> Arg {
        Arg::new("agent_help::db")
            .long("db")
            .global(true)
            .value_name("PATH")
            .value_parser(PathBufValueParser::new())
            .help(
                "The store, a SQLite file; else the environment variable `{const:DB_ENV}`, \
                 else `<name>/<name>.db` in the XDG data directory, `<name>` this tool's.",
            )
    }
}

impl Shared for All {
    const NAME: &'static str = "All";
    fn arg() -> Arg {
        Arg::new("agent_help::all")
            .long("all")
            .action(ArgAction::SetTrue)
            .help("Every one, not only those the command answers without it: its text says which.")
    }
}

/// The table of shared flags: each one's argument and its type's name.
fn table() -> [(Arg, &'static str); 3] {
    [
        (DryRun::arg(), DryRun::NAME),
        (Db::arg(), Db::NAME),
        (All::arg(), All::NAME),
    ]
}

/// The environment variable of tool `name` that holds `what`: `my-tool` and
/// `DB` make `MY_TOOL_DB`.
pub fn env_name(name: &str, what: &str) -> String {
    format!("{}_{what}", name.replace('-', "_").to_ascii_uppercase())
}

/// Implements clap's [`Args`] and [`FromArgMatches`] for a shared flag,
/// reading its one value with `$read`.
macro_rules! args {
    ($type:ident, $field:ident, $read:expr) => {
        impl FromArgMatches for $type {
            fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
                let read: fn(&ArgMatches, &str) -> _ = $read;
                Ok(Self {
                    $field: read(matches, Self::arg().get_id().as_str()),
                })
            }

            fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
                *self = Self::from_arg_matches(matches)?;
                Ok(())
            }
        }

        impl Args for $type {
            fn augment_args(command: Command) -> Command {
                command.arg(Self::arg())
            }

            fn augment_args_for_update(command: Command) -> Command {
                command.arg(Self::arg())
            }
        }
    };
}

args!(DryRun, dry_run, |m, id| m.get_flag(id));
args!(Db, db, |m, id| m.get_one::<PathBuf>(id).cloned());
args!(All, all, |m, id| m.get_flag(id));

/// Pushes a fault for each command of `tree`, a built command tree, that
/// declares a shared flag by hand, or takes more than [`MAX_OPTIONS`]
/// options of its own.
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
        if clap_s_own || arg.is_positional() || inherited.contains(id) {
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
