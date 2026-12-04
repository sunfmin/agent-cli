//! The shared flags, `agent_help::DryRun`, `Db`, `DbUrl` and `All`, and what
//! `agent_help::check` holds of a command's options: a shared flag declared
//! only through its type, and at most `MAX_OPTIONS` options of its own.

use std::ffi::OsString;
use std::path::PathBuf;

use agent_help::{All, Db, DbUrl, DryRun, FIELDS, Fault, Help, MAX_OPTIONS, Places, check};
use clap::{Arg, ArgAction, CommandFactory, Parser, Subcommand};

/// Keeps plans.
#[derive(Parser)]
#[command(name = "plans", verbatim_doc_comment)]
struct Plans {
    #[command(flatten)]
    db: Db,
    #[command(subcommand)]
    command: PlanCommand,
}

#[derive(Subcommand)]
enum PlanCommand {
    /// Adds a plan.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Add {
        /// The plan's name.
        #[arg(verbatim_doc_comment)]
        name: String,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Lists the open plans.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    List {
        #[command(flatten)]
        all: All,
    },
}

#[test]
fn the_shared_flags_through_their_types_are_accepted_and_parsed() {
    let help = Help::new(Plans::command());
    check(&help).unwrap();

    let plans = Plans::try_parse_from(["plans", "add", "q3", "--dry-run", "--db", "p.db"]).unwrap();
    assert_eq!(plans.db.db.as_deref(), Some("p.db".as_ref()));
    match plans.command {
        PlanCommand::Add { name, dry_run } => {
            assert_eq!(name, "q3");
            assert!(dry_run.dry_run);
        }
        PlanCommand::List { .. } => panic!("parsed `add` as `list`"),
    }
    let plans = Plans::try_parse_from(["plans", "list"]).unwrap();
    assert!(plans.db.db.is_none());
    assert!(matches!(plans.command, PlanCommand::List { all } if !all.all));
}

#[test]
fn a_shared_flag_s_help_is_written_once_and_names_the_tool_s_environment_variable() {
    let help = Help::new(Plans::command());
    let add = help.command_help(&["add"]).unwrap();
    assert!(
        add.contains(
            "- `--db <PATH>`: The store, a SQLite file; else the environment variable `PLANS_DB`, \
             else `plans/plans.db` in the XDG data directory"
        ),
        "{add}"
    );
    assert!(add.contains("- `--dry-run`: "), "{add}");
}

/// Keeps plans on Postgres.
#[derive(Parser)]
#[command(name = "plans", verbatim_doc_comment)]
struct ServedPlans {
    #[command(flatten)]
    db: DbUrl,
    #[command(subcommand)]
    command: PlanCommand,
}

#[test]
fn a_store_on_postgres_takes_db_as_a_url_through_its_own_type() {
    let help = Help::new(ServedPlans::command());
    check(&help).unwrap();
    let add = help.command_help(&["add"]).unwrap();
    assert!(
        add.contains(
            "- `--db <URL>`: The store, a Postgres connection string \
             (`postgres://user@host/db`, or `host=/run/postgresql dbname=db`); \
             else the environment variable `PLANS_DB`."
        ),
        "{add}"
    );
    let url = "host=/tmp/s dbname=plans";
    let plans = ServedPlans::try_parse_from(["plans", "list", "--db", url]).unwrap();
    assert_eq!(plans.db.db.as_deref(), Some(url.as_ref()));
}

#[test]
fn the_store_is_db_then_env_then_xdg_then_home() {
    let places = Places {
        env_db: Some("/env.db".into()),
        xdg_data_home: Some("/xdg".into()),
        home: Some("/home/u".into()),
    };
    let db = |db: &str| Db {
        db: Some(PathBuf::from(db)),
    };
    let path = |db: Db, places: &Places| db.path("my-tool", places);
    assert_eq!(path(db("/flag.db"), &places), Some("/flag.db".into()));
    assert_eq!(path(db(""), &places), Some("/env.db".into()));
    let no_env = Places {
        env_db: Some("".into()),
        ..places
    };
    assert_eq!(
        path(Db::default(), &no_env),
        Some("/xdg/my-tool/my-tool.db".into())
    );
    assert_eq!(
        path(
            Db::default(),
            &Places {
                xdg_data_home: None,
                ..no_env
            }
        ),
        Some("/home/u/.local/share/my-tool/my-tool.db".into())
    );
    assert_eq!(path(Db::default(), &Places::default()), None);
}

#[test]
fn places_are_read_from_the_tool_s_variables() {
    let var = |var: &str| match var {
        "MY_TOOL_DB" => Some(OsString::from("/env.db")),
        "XDG_DATA_HOME" => Some(OsString::from("/xdg")),
        _ => None,
    };
    assert_eq!(
        Places::read("my-tool", var, Some("/home/u".into())),
        Places {
            env_db: Some("/env.db".into()),
            xdg_data_home: Some("/xdg".into()),
            home: Some("/home/u".into()),
        }
    );
    assert_eq!(Places::read("my-tool", |_| None, None), Places::default());
}

#[test]
fn a_hand_written_dry_run_is_refused() {
    let tool = clap::Command::new("plans")
        .about("Keeps plans.")
        .subcommand(
            clap::Command::new("add")
                .about("Adds a plan.")
                .next_help_heading("Run by the agent")
                .arg(
                    Arg::new("dry_run")
                        .long("dry-run")
                        .action(ArgAction::SetTrue)
                        .help("Answers what it would add."),
                ),
        );
    let error = check(&Help::new(tool)).unwrap_err();
    assert_eq!(
        error.faults(),
        [Fault::HandWrittenFlag {
            command: "plans add".into(),
            flag: "--dry-run".into(),
            shared: "DryRun",
        }]
    );
    assert_eq!(
        error.to_string(),
        "`plans add` declares `--dry-run` by hand: flatten `agent_help::DryRun` in, \
         `#[command(flatten)]`, so it means in this tool what it means in every other"
    );
}

#[test]
fn a_hand_written_flag_under_the_shared_id_but_its_own_help_is_refused() {
    let tool = clap::Command::new("plans")
        .about("Keeps plans.")
        .subcommand(
            clap::Command::new("add")
                .about("Adds a plan.")
                .next_help_heading("Run by the agent")
                .arg(
                    Arg::new("agent_help::dry_run")
                        .long("dry-run")
                        .action(ArgAction::SetTrue)
                        .help("Answers what it would add."),
                ),
        );
    let error = check(&Help::new(tool)).unwrap_err();
    assert_eq!(
        error.faults(),
        [Fault::HandWrittenFlag {
            command: "plans add".into(),
            flag: "--dry-run".into(),
            shared: "DryRun",
        }]
    );
}

#[test]
fn a_command_over_the_bound_is_refused_naming_it_and_its_count() {
    let options = |n: usize| {
        (0..n).map(|i| {
            let name = named(format!("o{i}"));
            Arg::new(name).long(name).action(ArgAction::SetTrue)
        })
    };
    let tool = |n: usize| {
        clap::Command::new("plans")
            .about("Keeps plans.")
            .subcommand(
                clap::Command::new("add")
                    .about("Adds a plan.")
                    .next_help_heading("Run by the agent")
                    .arg(Arg::new("name").help("The name."))
                    .args(options(n)),
            )
    };
    // At the bound, a positional argument and `--help` aside: accepted.
    check(&Help::new(tool(MAX_OPTIONS))).unwrap();

    let error = check(&Help::new(tool(MAX_OPTIONS + 1))).unwrap_err();
    assert_eq!(
        error.faults(),
        [Fault::TooManyOptions {
            command: "plans add".into(),
            options: MAX_OPTIONS + 1,
            most: MAX_OPTIONS,
        }]
    );
}

#[test]
fn a_command_s_field_flags_do_not_count_and_a_switch_among_them_does() {
    // Shaped like sesame's `provider add <name>`: a flag per field of the
    // record it writes, each taking a value, and options of its own beside.
    let fields = |n: usize| {
        (0..n).map(|i| {
            let name = named(format!("f{i}"));
            let action = if i % 2 == 0 {
                ArgAction::Set
            } else {
                ArgAction::Append
            };
            Arg::new(name)
                .long(name)
                .help_heading(FIELDS)
                .action(action)
        })
    };
    let own = |n: usize| {
        (0..n).map(|i| {
            let name = named(format!("o{i}"));
            Arg::new(name).long(name).action(ArgAction::Append)
        })
    };
    let tool = |switch: bool| {
        let mut add = clap::Command::new("add")
            .about("Adds a provider.")
            .next_help_heading("Run by the agent")
            .arg(Arg::new("name").help("The name."))
            .args(fields(31))
            .args(own(MAX_OPTIONS));
        if switch {
            add = add.arg(
                Arg::new("fast")
                    .long("fast")
                    .help_heading(FIELDS)
                    .action(ArgAction::SetTrue),
            );
        }
        clap::Command::new("plans")
            .about("Keeps plans.")
            .subcommand(add)
    };
    check(&Help::new(tool(false))).unwrap();

    let error = check(&Help::new(tool(true))).unwrap_err();
    assert_eq!(
        error.faults(),
        [Fault::TooManyOptions {
            command: "plans add".into(),
            options: MAX_OPTIONS + 1,
            most: MAX_OPTIONS,
        }]
    );
}

#[test]
fn a_global_option_counts_only_where_it_is_declared() {
    let globals = (0..MAX_OPTIONS).map(|i| {
        let name = named(format!("g{i}"));
        Arg::new(name)
            .long(name)
            .global(true)
            .action(ArgAction::SetTrue)
    });
    let tool = clap::Command::new("plans")
        .about("Keeps plans.")
        .args(globals)
        .subcommand(
            clap::Command::new("add")
                .about("Adds a plan.")
                .next_help_heading("Run by the agent")
                .arg(Arg::new("x").long("x").action(ArgAction::SetTrue)),
        );
    check(&Help::new(tool)).unwrap();
}

/// `name` for as long as the test runs, as clap takes an argument's name.
fn named(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}
