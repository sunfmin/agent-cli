//! The `{{name}}` binary: it parses a command into a `Request`, carries it
//! to `handle` (in-process, the feature `local`), and prints its `Answer`
//! with the exit code the answer derives.
// {{#serve}}
//!
//! Its features choose the build: `local`, the default, calls `handle` in
//! this process; `serve` adds `{{name}} serve`, which serves that `handle`
//! over HTTP; `remote` carries each command to the server `--server` names.
//! The client build, `--no-default-features --features remote`, has no
//! `handle` and no store.
// {{/serve}}

use std::{
    ffi::OsString,
    io::{self, Write},
    process::ExitCode,
};

// {{#db|postgres}}
use agent_cli_runtime::changes::ChangesCommand;
// {{/db|postgres}}
// {{#jobs}}
use agent_cli_runtime::jobs::{JobCommand, Wait};
// {{/jobs}}
// {{#operators}}
use agent_cli_runtime::operator::{Confirm, OperatorCommand};
// {{/operators}}
// {{#session}}
use agent_cli_runtime::session::SessionCommand;
// {{/session}}
// {{#stream|db|postgres}}
use agent_cli_runtime::stream;
// {{/stream|db|postgres}}
// {{#support}}
use agent_cli_runtime::support::SupportCommand;
// {{/support}}
use agent_help::Help;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};

// Apart from the imports above, so its place does not hang on the name.
// {{#db|postgres}}
use {{crate}}_core::Added;
// {{/db|postgres}}
// {{#operators}}
#[cfg(feature = "remote")]
use {{crate}}_core::BINARY;
// {{/operators}}
// {{#session}}
// {{^operators}}
#[cfg(feature = "local")]
use {{crate}}_core::Caller;
// {{/operators}}
// {{/session}}
// {{#session|operators}}
#[cfg(any(feature = "serve", feature = "remote"))]
use {{crate}}_core::OPEN;
// {{/session|operators}}
// {{#serve}}
#[cfg(feature = "remote")]
use {{crate}}_core::SERVER;
// {{/serve}}
// {{#support}}
use {{crate}}_core::SUPPORT;
// {{/support}}
// {{#session}}
#[cfg(feature = "remote")]
use {{crate}}_core::TOKEN;
// {{/session}}
use {{crate}}_core::{Answer, Refusal, Request};
#[cfg(feature = "local")]
use {{crate}}_service as service;

// {{^serve}}
#[cfg(not(feature = "local"))]
compile_error!("no transport: build with the feature `local`");
// {{/serve}}
// {{#serve}}
#[cfg(not(any(feature = "local", feature = "remote")))]
compile_error!("no transport: build with the feature `local` or `remote`");
// {{/serve}}

/// What `--version` says: the release `packaging/release.sh` stamps,
/// `{{env}}RELEASE`, else Cargo.toml's version.
const VERSION: &str = match option_env!("{{env}}RELEASE") {
    Some(release) => release,
    None => env!("CARGO_PKG_VERSION"),
};

/// {{name}}: says what it is for in one line.
///
/// Every command prints one JSON object on stdout. A refused command prints `{"error": "…", "faults": [{"code", "message", "fix"}]}` and exits non-zero; its codes:
///
/// {table:refusal}
// {{#db|postgres|serve|stream}}
///
/// A command the runtime refused exits 1, its codes:
///
/// {table:runtime_refusal}
// {{/db|postgres|serve|stream}}
///
/// Run `{{name}} <command> --help` before a command's first run; start with `{{name}} doctor`.
#[derive(Parser)]
#[command(name = "{{name}}", version = VERSION)]
#[command(verbatim_doc_comment, disable_help_subcommand = true)]
struct Cli {
    // {{#db|postgres|serve}}
    #[command(flatten)]
    global: Global,
    // {{/db|postgres|serve}}
    #[command(subcommand)]
    command: Command,
}
// {{#db|postgres|serve}}

/// The flags every command takes.
#[derive(clap::Args)]
struct Global {
    // {{#db|postgres}}
    #[cfg(feature = "local")]
    #[command(flatten)]
    // {{#db}}
    db: agent_help::Db,
    // {{/db}}
    // {{#postgres}}
    db: agent_help::DbUrl,
    // {{/postgres}}
    // {{/db|postgres}}
    // {{#jobs}}
    /// How many jobs may run at once, kept in the store; else `{{env}}JOBS`, else half the cores.
    #[cfg(feature = "local")]
    #[arg(long, global = true, value_name = "N", verbatim_doc_comment)]
    jobs: Option<String>,
    // {{/jobs}}
    // {{#serve}}
    /// The server to run the command on, such as `http://127.0.0.1:7878`, instead of in this process; else the environment variable the manual names here.
    #[cfg(feature = "remote")]
    #[arg(long, global = true, env = SERVER, value_name = "URL", verbatim_doc_comment)]
    server: Option<String>,
    // {{/serve}}
    // {{#session}}
    /// The access token `login` or `session refresh` answered, sent to the server as `Authorization: Bearer <token>`; else the environment variable the manual names here.
    #[cfg(feature = "remote")]
    #[arg(long, global = true, env = TOKEN, hide_env_values = true, verbatim_doc_comment)]
    token: Option<String>,
    // {{/session}}
}
// {{/db|postgres|serve}}

#[derive(Subcommand)]
enum Command {
    /// Reads everything {{name}} needs, changes nothing, and names the fix of each finding.
    ///
    /// It reads the machine `handle` runs on. It answers `{"findings": [{"finding": "…", "fix": "…"}]}`, an empty list when all is well, and exits 0 either way.
    // {{#db|postgres}}
    ///
    /// It opens the store, migrating it, and reads its table: a store it cannot is a finding.
    // {{/db|postgres}}
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Doctor,
    // {{#db|postgres}}
    /// Works with the store.
    #[command(
        subcommand,
        next_help_heading = "Run by the agent",
        verbatim_doc_comment
    )]
    Db(DbCommand),
    /// Adds an entry with `text` to the store, unless one has it: a write.
    ///
    /// It answers `{"id": <n>, "changed": true, "undo": ["{{name}} remove <n>"]}`, or `"changed": false` and no `undo` when the entry was there: running the `undo` puts the store back as it was. With `--dry-run` it reads the store, writes nothing, and answers what the write would, its `undo` too.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Add {
        /// The entry's text.
        #[arg(verbatim_doc_comment)]
        text: String,
        /// The id the entry takes, as `remove`'s undo gives it; else the next free one.
        #[arg(long, verbatim_doc_comment)]
        id: Option<i64>,
        #[command(flatten)]
        dry_run: agent_help::DryRun,
    },
    /// Removes the entry `id` from the store, if it is there: a write, `add`'s undo.
    ///
    /// It answers `{"id": <n>, "changed": true, "undo": ["{{name}} add --id <n> -- '<text>'"]}`, or `"changed": false` and no `undo` when no entry has the id: running the `undo` puts the entry back, its id and text as they were. With `--dry-run` it reads the store, writes nothing, and answers what the write would, its `undo` too.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Remove {
        /// The entry's id, as `add` answered it.
        #[arg(verbatim_doc_comment)]
        id: i64,
        #[command(flatten)]
        dry_run: agent_help::DryRun,
    },
    /// Answers the entry an `add` answered: it reads `add`'s answer, as `{{name}} add <text> | {{name}} get -`.
    ///
    /// It answers `{"id": <n>, "text": "…", "cursor": "<cursor>"}`, `"text": null` when the entry is not there; `{{name}} changes --since <cursor>` answers every write after this read. An answer of another kind, version or field is refused (`agent-cli help compose`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Get {
        /// The file that holds `add`'s answer; `-` reads it from stdin.
        #[arg(verbatim_doc_comment)]
        answer: String,
    },
    /// Answers what the store's writes changed after a cursor, oldest first, and the cursor to pass next: a stream with `--follow`.
    ///
    /// It answers `{"changes": [{"cursor", "at", "kind", "id", "from", "to"}, …], "cursor": "<cursor>"}`: each change is what one write did to one thing, `from` and `to` its JSON before and after, `null` for one created or deleted, its personal fields masked. `get` and `db export` answer the cursor of what they read: `--since` it answers every write after that read, once. A cursor older than the changes the store keeps, 7 days, is refused `cursor_expired`: read the store whole again. With `--follow` it prints each change as `{"event": <change>}` as its write commits, until its reader closes it (`| head -1`) or `--limit` were printed, then the cursor past them (`agent-cli help database`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Changes(ChangesCommand),
    // {{/db|postgres}}
    // {{#jobs}}
    /// Adds the entries `one` and `two`, a checkpointed step each: a job.
    ///
    /// It answers at once `{"job": "<id>", "status": "queued", …}`; with `--wait`, its own answer, `{"filled": [<id>, <id>]}`. `{{name}} job follow <id>` prints each entry's id as its step adds it.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Fill {
        #[command(flatten)]
        wait: Wait,
    },
    /// Lists, shows, waits for, follows, cancels and resumes jobs.
    #[command(
        subcommand,
        next_help_heading = "Run by the agent",
        verbatim_doc_comment
    )]
    Job(JobCommand),
    // {{/jobs}}
    // {{#stream}}
    /// Counts the lines and bytes of stdin: a stream.
    ///
    /// It prints `{"event": {"lines": <n>}}` each `--every` lines, then its answer, `{"lines": <n>, "bytes": <n>}`. Served, it reads the caller's stdin, sent as the request's body.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Count {
        /// Prints an event each this many lines; 0 prints none.
        #[arg(long, default_value_t = 0, verbatim_doc_comment)]
        every: u64,
    },
    // {{/stream}}
    // {{#session}}
    /// Issues a user a session: a write, irreversible.
    ///
    /// It answers `{"user", "access", "access_expires", "refresh", "refresh_expires", "changed": true, "undo": null, "irreversible"}`: send the access token as `--token`, and trade the refresh token for the next pair with `{{name}} session refresh`. This login verifies no one, so only the operator runs it, in this process; served, it is refused `forbidden`.
    #[command(next_help_heading = "Run by the operator", verbatim_doc_comment)]
    Login {
        /// The user's id.
        #[arg(long, verbatim_doc_comment)]
        user: String,
    },
    /// Refreshes, ends and revokes sessions.
    #[command(
        subcommand,
        next_help_heading = "Run by the agent",
        verbatim_doc_comment
    )]
    Session(SessionCommand),
    /// Answers who calls: the operator in this process, served the user whose access token it sent.
    ///
    /// It answers `{"whoami": "operator"}`, or `{"whoami": {"user": "<id>"}}`.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Whoami,
    // {{/session}}
    // {{#operators}}
    /// Removes the entry `id` for good: irreversible, so planned first.
    ///
    /// Without `--confirm` it answers its plan, `{"plan": {"purged": <id>, "changed": true, "undo": null, "irreversible": "…"}, "plan_id", "plan_expires", "confirm": "--confirm <plan_id>", "changed": false}`, and removes nothing; with `--confirm <plan_id>` beside the same id, within 5 minutes, once, it removes the entry and answers the plan's answer. Unlike `remove`, it has no undo. It needs the role `admin` (`agent-cli help operators`).
    #[command(next_help_heading = "Run by the operator", verbatim_doc_comment)]
    Purge {
        /// The entry's id, as `add` answered it.
        #[arg(verbatim_doc_comment)]
        id: i64,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Issues, revokes and lists operators' credentials, and answers the audit of every write.
    #[command(
        subcommand,
        next_help_heading = "Run by the operator",
        verbatim_doc_comment
    )]
    Operator(OperatorCommand),
    // {{/operators}}
    // {{#support}}
    /// Sends support a user's feedback, lists their inbox, and lists, shows, replies to and closes tickets.
    ///
    /// A user sends feedback and reads their inbox with their session; an operator answers tickets with their credential (`agent-cli help support`). What the user gave is masked to an operator unless `--reveal`.
    #[command(
        subcommand,
        next_help_heading = "Run by the agent",
        verbatim_doc_comment
    )]
    Support(SupportCommand),
    // {{/support}}
    // {{#serve}}
    /// Serves every command over HTTP until it is killed.
    ///
    /// It prints `{"serving": "http://<address>"}` once it listens, then answers each `POST` of a command's `Request` to its path with its `Answer`: `{{name}} help api` lists the paths.
    // {{^session|operators}}
    /// It listens only on loopback.
    // {{/session|operators}}
    // {{#session}}
    /// Every command but `session refresh` and `session logout` needs a caller's access token, `Authorization: Bearer <token>`; the signing keys are `{{env}}SESSION_KEYS`'s (`agent-cli help sessions`).
    // {{/session}}
    // {{#operators}}
    // {{^session}}
    /// Every command needs an operator's credential, `X-Operator-Token: <token>`, that `{{name}} operator issue` issued, and the role the command needs (`agent-cli help operators`).
    // {{/session}}
    // {{#session}}
    /// An operator's credential, `X-Operator-Token: <token>`, that `{{name}} operator issue` issued, is taken in place of an access token; a user is called `user:<id>`, with the role `reader` (`agent-cli help operators`).
    // {{/session}}
    // {{/operators}}
    #[cfg(feature = "serve")]
    #[command(next_help_heading = "Run by the operator", verbatim_doc_comment)]
    Serve {
        // {{^session|operators}}
        /// The loopback address and port to listen on; port 0 takes a free one.
        // {{/session|operators}}
        // {{#session|operators}}
        /// The address and port to listen on; port 0 takes a free one.
        // {{/session|operators}}
        #[arg(long, default_value = "127.0.0.1:7878", verbatim_doc_comment)]
        listen: String,
    },
    // {{/serve}}
    /// Shows one topic of this manual, or all of it.
    ///
    /// `{{name}} help all` shows the whole manual. With no topic it answers what `{{name}} --help` does.
    // {{#serve}}
    /// `{{name}} help api` lists the HTTP API: each command's path, in a build with `serve` or `remote`.
    /// `{{name}} help openapi` answers it as an OpenAPI 3.1 document, its schemas derived from `Request` and `Answer`.
    // {{/serve}}
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Help {
        /// The topic, or `all`.
        #[arg(verbatim_doc_comment)]
        topic: Option<String>,
    },
}
// {{#db|postgres}}

#[derive(Subcommand)]
enum DbCommand {
    /// Answers the whole store as JSON.
    ///
    /// It answers `{"version": <n>, "tables": {"<table>": [{"<column>": <value>, …}, …]}, "cursor": "<cursor>"}`: `{{name}} changes --since <cursor>` answers every write after this read.
    #[command(verbatim_doc_comment)]
    Export,
}
// {{/db|postgres}}

/// The manual: every command, and the refusal codes.
fn help() -> Help {
    // {{^db|postgres|serve|stream}}
    Help::new(Cli::command()).table::<Refusal>("refusal")
    // {{/db|postgres|serve|stream}}
    // {{#db|postgres|serve|stream}}
    Help::new(Cli::command())
        .table::<Refusal>("refusal")
        .table::<agent_cli_runtime::Refusal>("runtime_refusal")
    // {{/db|postgres|serve|stream}}
}
// {{#serve}}

/// The HTTP API: every command's path, but those only this binary runs.
#[cfg(any(feature = "serve", feature = "remote"))]
fn api() -> agent_cli_runtime::serve::Api {
    // {{^db|postgres}}
    // {{^stream}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve"])
    // {{/stream}}
    // {{#stream}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve"]).streams(&["/count"])
    // {{/stream}}
    // {{/db|postgres}}
    // {{#db|postgres}}
    // {{^stream|jobs|support}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve"]).streams(&["/changes"])
    // {{/stream|jobs|support}}
    // {{#stream|jobs|support}}
    // {{^jobs}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve"])
    // {{/jobs}}
    // {{#jobs}}
    // {{^stream}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve", "job/run"])
    // {{/stream}}
    // {{#stream}}
    // {{#support}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve", "job/run"])
        .streams(&["/changes", "/count", "/job/follow"])
    // {{/support}}
    // {{^support}}
    agent_cli_runtime::serve::Api::new(&Cli::command(), &["help", "serve", "job/run"]).streams(&[
        "/changes",
        "/count",
        "/job/follow",
    ])
    // {{/support}}
    // {{/stream}}
    // {{/jobs}}
    // {{#stream}}
    // {{^jobs}}
        .streams(&["/changes", "/count"])
    // {{/jobs}}
    // {{/stream}}
    // {{^stream}}
    // {{#jobs}}
        .streams(&["/changes", "/job/follow"])
    // {{/jobs}}
    // {{^jobs}}
        .streams(&["/changes"])
    // {{/jobs}}
    // {{/stream}}
    // {{/stream|jobs|support}}
    // {{/db|postgres}}
    // {{#support}}
        .files_up_to(SUPPORT.file)
        .repeating("screenshot", SUPPORT.screenshots)
    // {{/support}}
}
// {{#session|operators}}

/// The credentials a guarded server takes, as `help openapi` declares them.
#[cfg(any(feature = "serve", feature = "remote"))]
// {{#operators}}
// {{^session}}
const SCHEMES: &[agent_cli_runtime::serve::Scheme] = &[agent_cli_runtime::serve::Scheme::Operator(
    agent_cli_runtime::operator::needs_of::<Request>,
)];
// {{/session}}
// {{#session}}
const SCHEMES: &[agent_cli_runtime::serve::Scheme] = &[
    agent_cli_runtime::serve::Scheme::Operator(agent_cli_runtime::operator::needs_of::<Request>),
    agent_cli_runtime::serve::Scheme::Bearer,
];
// {{/session}}
// {{/operators}}
// {{^operators}}
const SCHEMES: &[agent_cli_runtime::serve::Scheme] = &[agent_cli_runtime::serve::Scheme::Bearer];
// {{/operators}}
// {{/session|operators}}
// {{/serve}}

/// What the binary prints: Markdown help, or one JSON answer.
enum Printed {
    Help(String),
    Answer(Answer),
    // {{#stream|db|postgres|serve}}
    /// What a stream printed line by line, or a server first: its exit code.
    // {{^stream|db|postgres}}
    #[cfg(feature = "serve")]
    // {{/stream|db|postgres}}
    Done(u8),
    // {{/stream|db|postgres|serve}}
}

/// Runs `{{name}}` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let (text, code) = match run(args) {
        Printed::Help(markdown) => (markdown, 0),
        Printed::Answer(answer) => (json(&answer), answer.exit_code().get()),
        // {{#stream|db|postgres|serve}}
        // {{^stream|db|postgres}}
        #[cfg(feature = "serve")]
        // {{/stream|db|postgres}}
        Printed::Done(code) => (String::new(), code),
        // {{/stream|db|postgres|serve}}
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
    let matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        // `--version` and `-V`: `{{name}} <version>`.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return Printed::Help(error.to_string());
        }
        Err(error) => return usage(error),
    };
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => return usage(error),
    };
    // {{#session}}
    // {{^operators}}
    // A command run in this process is its operator's.
    #[cfg(feature = "local")]
    let operator = Caller::Operator;
    // {{/operators}}
    // {{/session}}
    // {{#db|postgres}}
    #[cfg(feature = "local")]
    let process = service::Process {
        db: cli.global.db.db.clone(),
        // {{#jobs}}
        jobs: cli.global.jobs.clone(),
        // {{/jobs}}
    };
    // {{/db|postgres}}
    // Carries a request to `handle` in this process.
    // {{^db|postgres}}
    // {{^stream}}
    #[cfg(feature = "local")]
    let local = service::handle;
    // {{/stream}}
    // {{#stream}}
    #[cfg(feature = "local")]
    let local = |request| {
        let (input, output) = (&mut io::empty(), &mut io::sink());
        service::handle(request, input, &mut stream::Events::to(output))
    };
    // {{/stream}}
    // {{/db|postgres}}
    // {{#db|postgres}}
    // {{#operators}}
    // The command's path, as a server's would be, for its audit row.
    #[cfg(feature = "local")]
    let path = agent_cli_runtime::serve::Api::path(&matches);
    // {{/operators}}
    #[cfg(feature = "local")]
    let local = |request| {
        let (input, output) = (&mut io::empty(), &mut io::sink());
        // {{^session|operators}}
        service::handle(&process, request, input, &mut stream::Events::to(output))
        // {{/session|operators}}
        // {{#session|operators}}
        let events = &mut stream::Events::to(output);
        // {{/session|operators}}
        // {{^operators}}
        // {{#session}}
        service::handle(&process, &operator, request, input, events)
        // {{/session}}
        // {{/operators}}
        // {{#operators}}
        service::local(&process, &path, request, input, events)
        // {{/operators}}
    };
    // {{/db|postgres}}
    // {{#serve}}
    #[cfg(not(feature = "local"))]
    let local = |_: Request| Answer::no_server();
    // Carries a request to the server `--server` names, else to `local`.
    let transport = |request: Request| {
        #[cfg(feature = "remote")]
        if let Some(server) = &cli.global.server {
            let path = agent_cli_runtime::serve::Api::path(&matches);
            // {{^session|operators}}
            return agent_cli_runtime::serve::call(server, &path, &request)
                .unwrap_or_else(Answer::from);
            // {{/session|operators}}
            // {{#session|operators}}
            return cli
                .global
                .authorized(|headers| {
                    agent_cli_runtime::serve::call_with(server, &path, &request, headers)
                })
                .unwrap_or_else(Answer::from);
            // {{/session|operators}}
        }
        local(request)
    };
    // {{/serve}}
    // {{^serve}}
    let transport = local;
    // {{/serve}}
    // {{#stream|db|postgres}}
    // Runs a stream command in this process, its lines printed as they come.
    // {{^db|postgres}}
    #[cfg(feature = "local")]
    let here = |request| {
        let (input, output) = (&mut io::stdin().lock(), &mut io::stdout());
        Printed::Done(stream::here(input, output, |input, events| {
            service::handle(request, input, events)
        }))
    };
    // {{/db|postgres}}
    // {{#db|postgres}}
    #[cfg(feature = "local")]
    let here = |request| {
        let (input, output) = (&mut io::stdin().lock(), &mut io::stdout());
        Printed::Done(stream::here(input, output, |input, events| {
            // {{^operators}}
            // {{^session}}
            service::handle(&process, request, input, events)
            // {{/session}}
            // {{#session}}
            service::handle(&process, &operator, request, input, events)
            // {{/session}}
            // {{/operators}}
            // {{#operators}}
            service::local(&process, &path, request, input, events)
            // {{/operators}}
        }))
    };
    // {{/db|postgres}}
    // {{#serve}}
    #[cfg(not(feature = "local"))]
    let here = |_: Request| Printed::Answer(Answer::no_server());
    // Runs a stream command on the server `--server` names, else `here`.
    let streamed = |request: Request| {
        #[cfg(feature = "remote")]
        if let Some(server) = &cli.global.server {
            let path = agent_cli_runtime::serve::Api::path(&matches);
            let output = &mut io::stdout();
            // {{^session|operators}}
            let code = stream::call::<_, Answer>(server, &path, &request, io::stdin(), output);
            // {{/session|operators}}
            // {{#session|operators}}
            let code = cli.global.authorized(|headers| {
                let input = io::stdin();
                stream::call_with::<_, Answer>(server, &path, &request, headers, input, output)
            });
            // {{/session|operators}}
            return Printed::Done(code);
        }
        here(request)
    };
    // {{/serve}}
    // {{^serve}}
    let streamed = here;
    // {{/serve}}
    // {{/stream|db|postgres}}
    let request = match cli.command {
        Command::Help { topic } => {
            // {{#serve}}
            #[cfg(any(feature = "serve", feature = "remote"))]
            match topic.as_deref() {
                Some("api") => return Printed::Help(api().markdown()),
                Some("openapi") => {
                    let own = <Refusal as agent_help::Table>::ENTRIES;
                    // {{^session|operators}}
                    let openapi = api().openapi::<Request, Answer>(own);
                    // {{/session|operators}}
                    // {{#session|operators}}
                    let openapi = api().guarded(SCHEMES, OPEN).openapi::<Request, Answer>(own);
                    // {{/session|operators}}
                    return Printed::Help(format!("{openapi}\n"));
                }
                _ => {}
            }
            // {{/serve}}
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
        // {{#db|postgres}}
        Command::Db(DbCommand::Export) => Request::DbExport,
        Command::Add {
            text,
            id,
            dry_run: agent_help::DryRun { dry_run },
        } => Request::Add { text, id, dry_run },
        Command::Remove {
            id,
            dry_run: agent_help::DryRun { dry_run },
        } => Request::Remove { id, dry_run },
        Command::Get { answer } => match agent_cli_runtime::input::read::<Added>(&answer) {
            Ok(added) => Request::Get { id: added.id },
            Err(refusal) => return Printed::Answer(refusal.into()),
        },
        Command::Changes(command) => return streamed(Request::Changes(command)),
        // {{/db|postgres}}
        // {{#jobs}}
        Command::Fill { wait } => Request::Fill { wait },
        // `run` is this binary's own: it is never sent to a server.
        Command::Job(command @ JobCommand::Run { .. }) => {
            return Printed::Answer(local(Request::Job(command)));
        }
        Command::Job(command @ JobCommand::Follow { .. }) => {
            return streamed(Request::Job(command));
        }
        Command::Job(command) => Request::Job(command),
        // {{/jobs}}
        // {{#stream}}
        Command::Count { every } => return streamed(Request::Count { every }),
        // {{/stream}}
        // {{#session}}
        Command::Login { user } => Request::Login { user },
        Command::Session(command) => Request::Session(command),
        Command::Whoami => Request::Whoami,
        // {{/session}}
        // {{#operators}}
        Command::Purge { id, confirm } => Request::Purge { id, confirm },
        Command::Operator(command) => Request::Operator(command),
        // {{/operators}}
        // {{#support}}
        Command::Support(command) => match command.request(SUPPORT) {
            Ok(request) => Request::Support(request),
            Err(refusal) => return Printed::Answer(refusal.into()),
        },
        // {{/support}}
        // {{#serve}}
        #[cfg(feature = "serve")]
        // {{^db|postgres}}
        Command::Serve { listen } => return serve(&listen),
        // {{/db|postgres}}
        // {{#db|postgres}}
        Command::Serve { listen } => return serve(process.clone(), &listen),
        // {{/db|postgres}}
        // {{/serve}}
    };
    Printed::Answer(transport(request))
}
// {{#serve}}

/// `{{name}} serve`: listens on `listen`, prints where, and answers each
/// request with the `handle` of this process until it is killed.
#[cfg(feature = "serve")]
// {{^db|postgres}}
fn serve(listen: &str) -> Printed {
// {{/db|postgres}}
// {{#db|postgres}}
fn serve(process: service::Process, listen: &str) -> Printed {
// {{/db|postgres}}
    // {{^session|operators}}
    let server = match agent_cli_runtime::serve::Server::bind(listen) {
        Ok(server) => server,
        Err(refusal) => return Printed::Answer(refusal.into()),
    };
    // {{/session|operators}}
    // {{#session|operators}}
    let guarded = |auth| agent_cli_runtime::serve::Server::guarded(listen, auth);
    let server = match service::authenticator(&process).and_then(guarded) {
        Ok(server) => server,
        Err(refusal) => return Printed::Answer(refusal.into()),
    };
    // {{/session|operators}}
    let serving = format!("http://{}", server.address());
    // {{^jobs}}
    let first = Answer::Serving { serving };
    // {{/jobs}}
    // {{#jobs}}
    // Its own jobs that were lost, run again from their last checkpoint.
    let first = match service::resume_lost(&process) {
        Ok(resumed) => Answer::Serving { serving, resumed },
        Err(refusal) => return Printed::Answer(refusal.into()),
    };
    // {{/jobs}}
    let _ = write!(io::stdout().lock(), "{}", json(&first));
    // {{^db|postgres}}
    // {{^stream}}
    server.run(&api(), service::handle);
    // {{/stream}}
    // {{#stream}}
    server.run_streams(&api(), service::handle);
    // {{/stream}}
    // {{/db|postgres}}
    // {{#db|postgres}}
    // {{#operators}}
    server.run_streams_as(&api(), move |call, request, input, events| {
        service::served(&process, call, request, input, events)
    });
    // {{/operators}}
    // {{^operators}}
    // {{^session}}
    server.run_streams(&api(), move |request, input, events| {
        service::handle(&process, request, input, events)
    });
    // {{/session}}
    // {{#session}}
    server.run_streams_as(&api(), move |call, request, input, events| {
        service::handle(&process, &caller(call), request, input, events)
    });
    // {{/session}}
    // {{/operators}}
    // {{/db|postgres}}
    Printed::Done(0)
}
// {{/serve}}
// {{#session}}
// {{^operators}}

/// Who calls a served command: the user its access token names, or anyone,
/// for an open one.
#[cfg(feature = "serve")]
fn caller(call: &agent_cli_runtime::serve::Call<Option<String>>) -> Caller {
    match &call.identity {
        Some(user) => Caller::User(user.clone()),
        None => Caller::Anyone,
    }
}
// {{/operators}}
// {{/session}}
// {{#session|operators}}

#[cfg(feature = "remote")]
impl Global {
    /// What `send` answers, given the headers that say who calls:
    // {{#operators}}
    /// the operator's credential and AI session (`agent-cli help operators`),
    // {{/operators}}
    // {{#session}}
    /// the client's access token, `--token`,
    // {{/session}}
    /// each when it has one.
    fn authorized<T>(&self, send: impl FnOnce(&[(&str, &str)]) -> T) -> T {
        let mut headers: Vec<(&str, String)> = Vec::new();
        // {{#operators}}
        headers.extend(agent_cli_runtime::operator::headers(BINARY));
        // {{/operators}}
        // {{#session}}
        if let Some(token) = &self.token {
            headers.push(("Authorization", format!("Bearer {token}")));
        }
        // {{/session}}
        let headers: Vec<(&str, &str)> = headers
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        send(&headers)
    }
}
// {{/session|operators}}

/// The answer to arguments clap refused.
fn usage(error: clap::Error) -> Printed {
    Printed::Answer(Answer::usage(error.to_string().trim_end().to_owned()))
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
