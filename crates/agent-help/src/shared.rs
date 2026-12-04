//! The flags many tools share, each one meaning, written once: a clap
//! [`Args`] type a tool flattens in, and what [`check`](crate::check) holds
//! of every command's options.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
/// command; [`Db::path`] says where the store is, as its help does.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub struct Db {
    /// The store, a SQLite file; else the environment variable `{const:DB_ENV}`, else `{const:DB_FILE}` in the XDG data directory, `~/.local/share` when `XDG_DATA_HOME` is unset.
    #[arg(
        id = "agent_help::db",
        long = "db",
        global = true,
        value_name = "PATH",
        verbatim_doc_comment
    )]
    pub db: Option<PathBuf>,
}

impl Db {
    /// The path of tool `name`'s store, as `--db`'s help says: `--db`, else
    /// `<NAME>_DB`, else `<name>/<name>.db` in `$XDG_DATA_HOME`, or in
    /// `~/.local/share` when it is unset; none when nothing says. An empty
    /// path counts as not given. [`Places::read`] reads `places`.
    pub fn path(&self, name: &str, places: &Places) -> Option<PathBuf> {
        if let Some(db) = given(self.db.as_deref()).or(given(places.env_db.as_deref())) {
            return Some(db.to_path_buf());
        }
        let data = if let Some(data) = given(places.xdg_data_home.as_deref()) {
            data.to_path_buf()
        } else {
            given(places.home.as_deref())?.join(".local").join("share")
        };
        Some(data.join(db_file(name)))
    }
}

/// `--db <URL>`, global: the tool's store on Postgres, a connection string.
/// Flatten it into the top command of a tool whose store is Postgres, in
/// place of [`Db`]: the runtime's `pg::Store` reads it, else `<NAME>_DB`.
#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub struct DbUrl {
    /// The store, a Postgres connection string (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`); else the environment variable `{const:DB_ENV}`.
    #[arg(
        id = "agent_help::db_url",
        long = "db",
        global = true,
        value_name = "URL",
        verbatim_doc_comment
    )]
    pub db: Option<PathBuf>,
}

/// What may say where a tool's store is besides `--db`, first one given
/// first, for [`Db::path`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// The environment variable `<NAME>_DB`, [`env_name`]`(name, "DB")`.
    pub env_db: Option<PathBuf>,
    /// `$XDG_DATA_HOME`.
    pub xdg_data_home: Option<PathBuf>,
    /// The user's home directory.
    pub home: Option<PathBuf>,
}

impl Places {
    /// Tool `name`'s places, the one list of the variables that say where
    /// its store is: `var` reads an environment variable and `home` is the
    /// user's home directory, which a tool passes from its process:
    ///
    /// ```
    /// let places = agent_help::Places::read("my-tool", |var| std::env::var_os(var), std::env::home_dir());
    /// let path = agent_help::Db::default().path("my-tool", &places);
    /// ```
    pub fn read(
        name: &str,
        var: impl Fn(&str) -> Option<OsString>,
        home: Option<PathBuf>,
    ) -> Places {
        Places {
            env_db: var(&env_name(name, "DB")).map(PathBuf::from),
            xdg_data_home: var("XDG_DATA_HOME").map(PathBuf::from),
            home,
        }
    }
}

/// Tool `name`'s store within its data directory, `<name>/<name>.db`: what
/// `{const:DB_FILE}` stands for in `--db`'s help.
pub(crate) fn db_file(name: &str) -> String {
    format!("{name}/{name}.db")
}

/// `path`, unless it is missing or empty.
fn given(path: Option<&Path>) -> Option<&Path> {
    match path {
        Some(path) if !path.as_os_str().is_empty() => Some(path),
        _ => None,
    }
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
        (DbUrl::augment_args(Command::new("")), "DbUrl"),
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
        // A long flag may be shared by more than one type, `--db` by `Db`
        // and `DbUrl`: the argument is one of them, whole. The first type
        // of its long name is the one a fault names.
        let mut first: Option<&(Arg, &'static str)> = None;
        let mut whole = false;
        for entry in table {
            let (shared, _) = entry;
            if shared.get_long().is_none() || shared.get_long() != arg.get_long() {
                continue;
            }
            if first.is_none() {
                first = Some(entry);
            }
            whole = whole
                || (shared.get_id() == arg.get_id()
                    && shared.get_help().map(ToString::to_string)
                        == arg.get_help().map(ToString::to_string));
        }
        if let (Some((shared, name)), false) = (first, whole) {
            faults.push(Fault::HandWrittenFlag {
                command: title.to_owned(),
                flag: format!("--{}", shared.get_long().unwrap_or_default()),
                shared: name,
            });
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
