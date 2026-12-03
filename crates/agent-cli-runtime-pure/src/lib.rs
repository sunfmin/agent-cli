//! What `agent-cli-runtime` decides, with no I/O, checked by Flux: where a
//! tool's store is, which migration step its store needs next, whether an
//! address may be listened on, which path a command has, and every refusal
//! with its fix, HTTP status and exit code. `agent-cli-runtime` reads the
//! world, asks these functions, and acts.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
};

use agent_help::{Help, Table};

/// The exit code of every refusal: a refusal exits non-zero, and the runtime
/// has no command whose job is to fail a hook.
pub const REFUSED: u8 = 1;

/// The one method of a tool's HTTP API: every command is a `POST` of its
/// `Request` to its path.
pub const METHOD: &str = "POST";

/// Why agent-cli-runtime refused: the codes a tool with `db` or `serve` may
/// answer besides its own, each with its fix.
#[derive(Clone, Debug, PartialEq, Eq, Help)]
pub enum Refusal {
    /// The store is at a version newer than this binary knows: a newer version of the tool wrote it, and an older one never writes it. Upgrade the tool, then run the command again.
    StoreNewer { store: i64, known: usize },
    /// Nothing says where the store is: no `--db`, no `<NAME>_DB`, no `XDG_DATA_HOME` and no home directory. Pass `--db <path>`.
    NoStorePath { env: String },
    /// SQLite could not open, migrate, read or write the store; the message is SQLite's.
    Store { message: String },
    /// The listen address is not an IP address and a port, such as `127.0.0.1:7878`.
    BadListen { listen: String },
    /// The address could not be listened on, such as a port another process holds; the message is the system's.
    ListenFailed { listen: String, message: String },
    /// The listen address is not loopback. A tool serves another machine only once its own decision record decides its auth; until then it listens on `127.0.0.1`.
    NotLoopback { listen: String },
    /// No command has this method and path: every command is a `POST` to the path `<name> help api` lists.
    UnknownPath { method: String, path: String },
    /// The request's body is not a request of this tool, as JSON.
    BadRequest { message: String },
    /// The server named by `--server` or `<NAME>_SERVER` could not be reached.
    Unreachable { server: String, message: String },
    /// The server answered with something that is not this tool's answer, as JSON: it is not this tool's server, or not the same version.
    BadAnswer { status: u16, message: String },
}

impl Refusal {
    /// The refusal's code, as a tool prints it, e.g. `store_newer`.
    pub fn code(&self) -> &'static str {
        self.entry().name
    }

    /// What was refused, in one sentence.
    pub fn message(&self) -> String {
        match self {
            Refusal::StoreNewer { store, known } => format!(
                "the store is at version {store}, and this binary knows versions 0 to {known}"
            ),
            Refusal::NoStorePath { env } => format!(
                "no --db, no {env}, no XDG_DATA_HOME and no home directory say where the store is"
            ),
            Refusal::Store { message } => format!("the store: {message}"),
            Refusal::BadListen { listen } => {
                format!("{listen} is not an IP address and a port")
            }
            Refusal::ListenFailed { listen, message } => {
                format!("{listen} could not be listened on: {message}")
            }
            Refusal::NotLoopback { listen } => format!("{listen} is not a loopback address"),
            Refusal::UnknownPath { method, path } => {
                format!("no command answers {method} {path}")
            }
            Refusal::BadRequest { message } => {
                format!("the request is not one this tool reads: {message}")
            }
            Refusal::Unreachable { server, message } => {
                format!("the server {server} could not be reached: {message}")
            }
            Refusal::BadAnswer { status, message } => format!(
                "the server answered HTTP {status} with something that is not this tool's answer: {message}"
            ),
        }
    }

    /// The one thing to do about it.
    pub fn fix(&self) -> String {
        match self {
            Refusal::StoreNewer { .. } => {
                "upgrade the tool to the version that wrote the store, then run the command again"
                    .to_owned()
            }
            Refusal::NoStorePath { env } => format!("pass --db <path>, or set {env}"),
            Refusal::Store { .. } => {
                "check that the store's path is a file this user can write, then run the command again"
                    .to_owned()
            }
            Refusal::BadListen { .. } => "listen on an IP address and a port, such as 127.0.0.1:7878".to_owned(),
            Refusal::ListenFailed { .. } => {
                "listen on a port no other process holds, or on port 0 for a free one".to_owned()
            }
            Refusal::NotLoopback { .. } => "listen on 127.0.0.1; serving another machine needs the tool's own decision record on its auth first".to_owned(),
            Refusal::UnknownPath { .. } => format!(
                "{METHOD} to one of the paths `<name> help api` lists"
            ),
            Refusal::BadRequest { .. } => "send the request the tool's own client sends: run the same command with --server".to_owned(),
            Refusal::Unreachable { .. } => "start the server with `<name> serve`, or check --server".to_owned(),
            Refusal::BadAnswer { .. } => "point --server at a server of this tool, at the same version as this binary".to_owned(),
        }
    }

    /// The HTTP status a server answers this refusal with.
    pub fn http_status(&self) -> u16 {
        status_of(self.code())
    }
}

/// The HTTP status of the refusal whose code is `code`: the one home of each
/// refusal's status, so a client that reads only the code derives the same
/// status its server sent. A code this table does not know is a 500.
pub fn status_of(code: &str) -> u16 {
    match code {
        "no_store_path" | "bad_listen" | "not_loopback" | "bad_request" => 400,
        "unknown_path" => 404,
        "store_newer" => 409,
        "unreachable" | "bad_answer" => 502,
        _ => 500,
    }
}

/// The environment variable of tool `name` that holds `what`: `my-tool` and
/// `DB` make `MY_TOOL_DB`.
pub fn env_name(name: &str, what: &str) -> String {
    let mut env = String::new();
    for c in name.chars() {
        if c == '-' {
            env.push('_');
        } else {
            env.push(c.to_ascii_uppercase());
        }
    }
    env.push('_');
    env.push_str(what);
    env
}

/// What may say where a tool's store is, first one given first; an empty
/// path counts as not given.
#[derive(Clone, Copy, Debug, Default)]
pub struct Places<'a> {
    /// `--db <path>`.
    pub db: Option<&'a Path>,
    /// The environment variable `<NAME>_DB`.
    pub env_db: Option<&'a Path>,
    /// `$XDG_DATA_HOME`.
    pub xdg_data_home: Option<&'a Path>,
    /// The user's home directory.
    pub home: Option<&'a Path>,
}

/// The path of tool `name`'s store: `--db`, else `<NAME>_DB`, else
/// `$XDG_DATA_HOME/<name>/<name>.db`, `~/.local/share` standing for an unset
/// `XDG_DATA_HOME`.
pub fn store_path(name: &str, places: Places<'_>) -> Result<PathBuf, Refusal> {
    if let Some(db) = given(places.db) {
        return Ok(db.to_path_buf());
    }
    if let Some(db) = given(places.env_db) {
        return Ok(db.to_path_buf());
    }
    let data = if let Some(data) = given(places.xdg_data_home) {
        data.to_path_buf()
    } else if let Some(home) = given(places.home) {
        home.join(".local").join("share")
    } else {
        return Err(Refusal::NoStorePath {
            env: env_name(name, "DB"),
        });
    };
    Ok(data.join(name).join(format!("{name}.db")))
}

/// `path`, unless it is missing or empty.
fn given(path: Option<&Path>) -> Option<&Path> {
    match path {
        Some(path) if !path.as_os_str().is_empty() => Some(path),
        _ => None,
    }
}

/// The index, in a tool's list of `steps` migration steps, of the step a
/// store at `version` (SQLite's `user_version`) runs next: none when it is
/// at the last step's version. Step `i` takes the store to version `i + 1`.
/// A store past every step, or at a version below 0, was not written by this
/// binary: `store_newer`.
pub fn next_step(version: i64, steps: usize) -> Result<Option<usize>, Refusal> {
    let newer = Refusal::StoreNewer {
        store: version,
        known: steps,
    };
    let Ok(at) = usize::try_from(version) else {
        return Err(newer);
    };
    if at < steps {
        Ok(Some(at))
    } else if at == steps {
        Ok(None)
    } else {
        Err(newer)
    }
}

/// The address `listen` names, if it may be listened on: an IP address and
/// a port, the address loopback.
pub fn listen(listen: &str) -> Result<SocketAddr, Refusal> {
    let Ok(address) = listen.parse::<SocketAddr>() else {
        return Err(Refusal::BadListen {
            listen: listen.to_owned(),
        });
    };
    if address.ip().is_loopback() {
        Ok(address)
    } else {
        Err(Refusal::NotLoopback {
            listen: listen.to_owned(),
        })
    }
}

/// The HTTP path of the command named by `names`, from the tool's first
/// subcommand down: `["db", "export"]` is `/db/export`.
pub fn path_of(names: &[&str]) -> String {
    let mut path = String::new();
    for name in names {
        path.push('/');
        path.push_str(name);
    }
    path
}

/// Whether `method` and `path` name one of the tool's command `paths`.
pub fn route(method: &str, path: &str, paths: &[String]) -> Result<(), Refusal> {
    if method == METHOD {
        for known in paths {
            if known == path {
                return Ok(());
            }
        }
    }
    Err(Refusal::UnknownPath {
        method: method.to_owned(),
        path: path.to_owned(),
    })
}

/// One item of `<name> help api`: the command's method and `path`, then its
/// `line`, the first line of its help.
pub fn api_item(path: &str, line: &str) -> String {
    format!("- `{METHOD} {path}`: {line}\n")
}
