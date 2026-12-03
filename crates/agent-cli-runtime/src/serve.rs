//! A tool's `handle` over HTTP (`agent-cli help serve`): [`Server`] serves
//! it, [`call`] carries a `Request` to it, [`Api`] names its paths. The
//! bodies are the tool's `Request` and `Answer` themselves, as JSON, and the
//! status is the answer's ([`Outcome::http_status`]).

use std::{net::SocketAddr, sync::Arc, thread};

use clap::{ArgMatches, Command};
use serde::{Serialize, de::DeserializeOwned};

use crate::{Outcome, Refusal, Refused, api_item, listen, path_of, route};

/// The tool's HTTP API: one path per command of its clap tree.
pub struct Api {
    /// Each command's path and the first line of its help, in the tree's
    /// order.
    commands: Vec<(String, String)>,
}

impl Api {
    /// The API of the tool whose clap command is `command`: every command
    /// that has no subcommands, except those under the paths named in
    /// `local`, which the binary answers itself: `help`, `serve`, and with
    /// jobs `job/run` and `job/follow`.
    pub fn new(command: &Command, local: &[&str]) -> Api {
        let mut commands = Vec::new();
        walk(command, &mut Vec::new(), local, &mut commands);
        Api { commands }
    }

    /// Every command's path.
    pub fn paths(&self) -> Vec<String> {
        self.commands.iter().map(|(path, _)| path.clone()).collect()
    }

    /// `<name> help api`: a Markdown list, one item per command, its method
    /// and path, then its line.
    pub fn markdown(&self) -> String {
        let mut markdown = String::new();
        for (path, line) in &self.commands {
            markdown.push_str(&api_item(path, line));
        }
        markdown
    }

    /// The path of the command clap parsed into `matches`, the tool's own.
    pub fn path(matches: &ArgMatches) -> String {
        let mut names = Vec::new();
        let mut matches = matches;
        while let Some((name, sub)) = matches.subcommand() {
            names.push(name);
            matches = sub;
        }
        path_of(&names)
    }
}

/// Adds `command`, named by `names` from the top, or each command under it,
/// but none under a path in `local`.
fn walk<'a>(
    command: &'a Command,
    names: &mut Vec<&'a str>,
    local: &[&str],
    commands: &mut Vec<(String, String)>,
) {
    let path = path_of(names);
    if local.contains(&path.trim_start_matches('/')) {
        return;
    }
    if !command.has_subcommands() {
        let about = command.get_about().map(ToString::to_string);
        let line = about.as_deref().and_then(|about| about.lines().next());
        commands.push((path, line.unwrap_or_default().to_owned()));
        return;
    }
    for sub in command.get_subcommands() {
        names.push(sub.get_name());
        walk(sub, names, local, commands);
        names.pop();
    }
}

/// A tool's server, listening.
pub struct Server {
    http: tiny_http::Server,
}

impl Server {
    /// Listens on `listen`, an IP address and a port, which must be loopback
    /// (`not_loopback` otherwise); port 0 takes a free one.
    pub fn bind(listen_on: &str) -> Result<Server, Refusal> {
        let address = listen(listen_on)?;
        let http = tiny_http::Server::http(address).map_err(|error| Refusal::ListenFailed {
            listen: listen_on.to_owned(),
            message: error.to_string(),
        })?;
        Ok(Server { http })
    }

    /// The address it listens on, its port chosen.
    pub fn address(&self) -> SocketAddr {
        self.http
            .server_addr()
            .to_ip()
            .expect("bound to an IP address")
    }

    /// Answers each request with `handle`, on a thread of its own, until the
    /// process ends: a `POST` to one of `api`'s paths whose body is a
    /// `Request` is answered with the `Answer` and its status; anything else
    /// with the refusal (`unknown_path`, `bad_request`).
    pub fn run<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(Q) -> A + Send + Sync + 'static,
    {
        let handle = Arc::new(handle);
        let paths = Arc::new(api.paths());
        for request in self.http.incoming_requests() {
            let handle = Arc::clone(&handle);
            let paths = Arc::clone(&paths);
            thread::spawn(move || answer(request, &paths, &*handle));
        }
    }
}

/// Answers one request.
fn answer<Q: DeserializeOwned, A: Serialize + Outcome>(
    mut request: tiny_http::Request,
    paths: &[String],
    handle: &dyn Fn(Q) -> A,
) {
    let (status, body) = match served(&mut request, paths, handle) {
        Ok(answer) => (answer.http_status(), serde_json::to_string(&answer)),
        Err(refusal) => {
            let refused = Refused::from(refusal);
            (refused.http_status(), serde_json::to_string(&refused))
        }
    };
    let json = tiny_http::Header::from_bytes("Content-Type", "application/json")
        .expect("a header of ASCII");
    let response = tiny_http::Response::from_string(body.unwrap_or_default())
        .with_status_code(status)
        .with_header(json);
    // A client that left has no one to answer.
    let _ = request.respond(response);
}

/// The answer to `request`, or why it is refused.
fn served<Q: DeserializeOwned, A>(
    request: &mut tiny_http::Request,
    paths: &[String],
    handle: &dyn Fn(Q) -> A,
) -> Result<A, Refusal> {
    route(request.method().as_str(), request.url(), paths)?;
    let mut body = String::new();
    request
        .as_reader()
        .read_to_string(&mut body)
        .map_err(bad_request)?;
    let request = serde_json::from_str(&body).map_err(bad_request)?;
    Ok(handle(request))
}

/// A body that is not a request.
fn bad_request(error: impl ToString) -> Refusal {
    Refusal::BadRequest {
        message: error.to_string(),
    }
}

/// Carries `request` to the command at `path` of the server at `server`
/// (`http://127.0.0.1:7878`) and answers what it answered, whatever its
/// status: `unreachable` when there is no server there, `bad_answer` when
/// what it answered is not an `A`.
pub fn call<Q: Serialize, A: DeserializeOwned>(
    server: &str,
    path: &str,
    request: &Q,
) -> Result<A, Refusal> {
    let url = format!("{}{path}", server.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let unreachable = |error: ureq::Error| Refusal::Unreachable {
        server: server.to_owned(),
        message: error.to_string(),
    };
    let mut response = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(request).unwrap_or_default())
        .map_err(unreachable)?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    serde_json::from_str(&body).map_err(|error| Refusal::BadAnswer {
        status,
        message: format!("{error}: {body}"),
    })
}
