//! A tool's `handle` over HTTP (`agent-cli help serve`): [`Server`] serves
//! it, [`call`] carries a `Request` to it, [`Api`] names its paths. The
//! bodies are the tool's `Request` and `Answer` themselves, as JSON, and the
//! status is the answer's ([`Outcome::http_status`]). A server on an
//! address that is not loopback is [`Server::guarded`] by the tool's
//! [`Authenticator`], whose answer, the caller's identity, `handle` takes
//! beside the `Request` ([`Server::run_as`]). With `stream`, a
//! stream command's path is served by [`Server::run_streams`] and called by
//! [`crate::stream::call`].

use std::{net::SocketAddr, sync::Arc, thread};

use clap::{ArgMatches, Command};
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

#[cfg(feature = "stream")]
use crate::stream::Events;
use crate::{
    Entry, JSON, METHOD, NDJSON, Outcome, Refusal, Refused, api_item, code_schema, listen, path_of,
    route,
};

/// The tool's HTTP API: one path per command of its clap tree.
pub struct Api {
    /// The tool's name, version and the first line of its help, as
    /// `help openapi` names it.
    info: Value,
    /// Each command's path and the first line of its help, in the tree's
    /// order.
    commands: Vec<(String, String)>,
    /// The paths of the stream commands.
    streams: Vec<String>,
}

impl Api {
    /// The API of the tool whose clap command is `command`: every command
    /// that has no subcommands, except those under the paths named in
    /// `local`, which the binary answers itself: `help`, `serve`, and with
    /// jobs `job/run`.
    pub fn new(command: &Command, local: &[&str]) -> Api {
        let mut commands = Vec::new();
        walk(command, &mut Vec::new(), local, &mut commands);
        let about = command.get_about().map(ToString::to_string);
        let info = json!({
            "title": command.get_name(),
            "version": command.get_version().unwrap_or_default(),
            "description": about.unwrap_or_default(),
        });
        Api {
            info,
            commands,
            streams: Vec::new(),
        }
    }

    /// The same API, the commands at `paths` streams (`/note/count`; with
    /// jobs `/job/follow`): [`Server::run_streams`] serves them as such and
    /// `help api` says so.
    pub fn streams(mut self, paths: &[&str]) -> Api {
        self.streams = paths.iter().map(|path| (*path).to_owned()).collect();
        self
    }

    /// Whether the command at `path` is a stream.
    pub fn is_stream(&self, path: &str) -> bool {
        self.streams.iter().any(|stream| stream == path)
    }

    /// Every command's path.
    pub fn paths(&self) -> Vec<String> {
        self.commands.iter().map(|(path, _)| path.clone()).collect()
    }

    /// `<name> help openapi`: the same paths as an OpenAPI 3.1 document. Its
    /// schemas are derived by `schemars` from the tool's types, `Q` its
    /// `Request` and `A` its `Answer`: each command's operation, its id the
    /// path and its summary the line, takes a `Q` and answers an `A`, and
    /// any status from 400 up a `Refusal`, the runtime's refused shape, its
    /// codes the runtime's and then `own`, the tool's refusal table. A
    /// stream's bodies are NDJSON: the `Q` as the first line, then its
    /// input; its events, then the `A` as the last line.
    pub fn openapi<Q: JsonSchema, A: JsonSchema>(&self, own: &[Entry]) -> Value {
        let settings = SchemaSettings::draft2020_12().with(|settings| {
            settings.definitions_path = "/components/schemas".into();
            settings.meta_schema = None;
        });
        let mut generator = settings.into_generator();
        let request = generator.subschema_for::<Q>();
        let answer = generator.subschema_for::<A>();
        let mut schemas = generator.take_definitions(true);
        schemas.insert("Refusal".to_owned(), refusal_schema(own));
        let refused = json!({
            "description": "The command was refused.",
            "content": { JSON: { "schema": { "$ref": "#/components/schemas/Refusal" } } },
        });
        let mut paths = Map::new();
        for (path, line) in &self.commands {
            let content = if self.is_stream(path) { NDJSON } else { JSON };
            let operation = json!({
                "operationId": path,
                "summary": line,
                "requestBody": {
                    "required": true,
                    "content": { content: { "schema": request } },
                },
                "responses": {
                    "200": {
                        "description": "The command's answer.",
                        "content": { content: { "schema": answer } },
                    },
                    "4XX": refused,
                    "5XX": refused,
                },
            });
            paths.insert(path.clone(), json!({ METHOD.to_lowercase(): operation }));
        }
        json!({
            "openapi": "3.1.0",
            "info": self.info,
            "paths": paths,
            "components": { "schemas": schemas },
        })
    }

    /// `<name> help api`: a Markdown list, one item per command, its method
    /// and path, then its line.
    pub fn markdown(&self) -> String {
        let mut markdown = String::new();
        for (path, line) in &self.commands {
            markdown.push_str(&api_item(path, line, self.is_stream(path)));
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

/// What a tool gives its server to know who calls: its core's type of a
/// caller's identity, read from the request's headers, which `handle`
/// takes beside the `Request`. With one, a server may listen on an address
/// that is not loopback ([`Server::guarded`]); how a caller logs in and how
/// its credential is kept are the tool's own decision record's.
pub trait Authenticator: Send + Sync + 'static {
    /// Who calls, as the tool's core says it.
    type Identity;

    /// The paths of the commands any caller may call (a health check, the
    /// login itself): they are never authenticated, and `handle` takes
    /// [`Authenticator::anyone`].
    fn open(&self) -> &[&str];

    /// The identity of a caller of an open command.
    fn anyone(&self) -> Self::Identity;

    /// The identity of the caller whose request carries `headers`, or why
    /// it is refused: `no_credential`, `bad_credential` or
    /// `credential_expired` (401), `forbidden` (403).
    fn authenticate(&self, headers: &Headers<'_>) -> Result<Self::Identity, Refusal>;
}

/// The authenticator of a server on loopback: every caller is the one
/// user of its machine, `()`.
pub struct Loopback;

impl Authenticator for Loopback {
    type Identity = ();

    fn open(&self) -> &[&str] {
        &[]
    }

    fn anyone(&self) {}

    fn authenticate(&self, _: &Headers<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A request's headers, as an [`Authenticator`] reads them.
pub struct Headers<'a>(&'a [tiny_http::Header]);

impl Headers<'_> {
    /// The value of the header `name`, its case ignored.
    pub fn get(&self, name: &str) -> Option<&str> {
        let header = self
            .0
            .iter()
            .find(|header| header.field.as_str().as_str().eq_ignore_ascii_case(name))?;
        Some(header.value.as_str())
    }

    /// The token of `Authorization: Bearer <token>`.
    pub fn bearer(&self) -> Option<&str> {
        self.get("Authorization")?.strip_prefix("Bearer ")
    }
}

/// A tool's server, listening, `Au` its authenticator.
pub struct Server<Au = Loopback> {
    http: tiny_http::Server,
    auth: Arc<Au>,
}

impl Server {
    /// Listens on `listen`, an IP address and a port, which must be loopback
    /// (`not_loopback` otherwise); port 0 takes a free one.
    pub fn bind(listen_on: &str) -> Result<Server, Refusal> {
        Server::listening(listen_on, false, Loopback)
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
        self.run_as(api, move |_: &(), query| handle(query));
    }

    /// Answers as [`Server::run`] does, `handle` a stream tool's, which
    /// also takes a reader and an event sink: a stream command, one of
    /// `api`'s [`Api::streams`], reads the request's body after its first
    /// line, the `Request`, and answers its events and its answer as a
    /// chunked body, status 200, as each is emitted; any other command
    /// reads nothing and its events go nowhere.
    #[cfg(feature = "stream")]
    pub fn run_streams<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(Q, &mut dyn std::io::BufRead, &mut Events<'_>) -> A + Send + Sync + 'static,
    {
        self.run_streams_as(api, move |_: &(), query, input, events| {
            handle(query, input, events)
        });
    }
}

impl<Au: Authenticator> Server<Au> {
    /// Listens on `listen`, any IP address and a port, every command but
    /// `auth`'s open ones answered only to a caller `auth` knows; port 0
    /// takes a free one.
    pub fn guarded(listen_on: &str, auth: Au) -> Result<Server<Au>, Refusal> {
        Server::listening(listen_on, true, auth)
    }

    /// Listens on `listen_on`, guarded by `auth` or loopback.
    fn listening(listen_on: &str, guarded: bool, auth: Au) -> Result<Server<Au>, Refusal> {
        let address = listen(listen_on, guarded)?;
        let http = tiny_http::Server::http(address).map_err(|error| Refusal::ListenFailed {
            listen: listen_on.to_owned(),
            message: error.to_string(),
        })?;
        Ok(Server {
            http,
            auth: Arc::new(auth),
        })
    }

    /// The address it listens on, its port chosen.
    pub fn address(&self) -> SocketAddr {
        self.http
            .server_addr()
            .to_ip()
            .expect("bound to an IP address")
    }

    /// Answers as [`Server::run`] does, `handle` taking the caller's
    /// identity beside the `Request`; a caller the authenticator refuses is
    /// answered its refusal, and `handle` is not called.
    pub fn run_as<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(&Au::Identity, Q) -> A + Send + Sync + 'static,
    {
        let handle = Arc::new(handle);
        let paths = Arc::new(api.paths());
        for request in self.http.incoming_requests() {
            let (handle, paths) = (Arc::clone(&handle), Arc::clone(&paths));
            let auth = Arc::clone(&self.auth);
            thread::spawn(move || answer(request, &paths, &*auth, &*handle));
        }
    }

    /// Answers as [`Server::run_streams`] does, `handle` taking the
    /// caller's identity as [`Server::run_as`]'s does.
    #[cfg(feature = "stream")]
    pub fn run_streams_as<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(&Au::Identity, Q, &mut dyn std::io::BufRead, &mut Events<'_>) -> A
            + Send
            + Sync
            + 'static,
    {
        let handle = Arc::new(handle);
        let paths = Arc::new(api.paths());
        let streams = Arc::new(api.streams.clone());
        for request in self.http.incoming_requests() {
            let (handle, paths) = (Arc::clone(&handle), Arc::clone(&paths));
            let (streams, auth) = (Arc::clone(&streams), Arc::clone(&self.auth));
            thread::spawn(move || {
                let stream = route(request.method().as_str(), request.url(), &paths).is_ok()
                    && streams.iter().any(|stream| stream == request.url());
                if !stream {
                    return answer(request, &paths, &*auth, &|caller, query| {
                        handle(
                            caller,
                            query,
                            &mut std::io::empty(),
                            &mut Events::to(&mut std::io::sink()),
                        )
                    });
                }
                match caller(&*auth, &request) {
                    Ok(caller) => crate::stream::serve(request, &|query, input, events| {
                        handle(&caller, query, input, events)
                    }),
                    Err(refusal) => respond::<A>(request, Err(refusal)),
                }
            });
        }
    }
}

/// Who sends `request`: anyone, to an open command, or whom `auth` answers.
fn caller<Au: Authenticator>(
    auth: &Au,
    request: &tiny_http::Request,
) -> Result<Au::Identity, Refusal> {
    if auth.open().contains(&request.url()) {
        return Ok(auth.anyone());
    }
    auth.authenticate(&Headers(request.headers()))
}

/// Answers one request.
fn answer<Au: Authenticator, Q: DeserializeOwned, A: Serialize + Outcome>(
    mut request: tiny_http::Request,
    paths: &[String],
    auth: &Au,
    handle: &dyn Fn(&Au::Identity, Q) -> A,
) {
    let answered = served(&mut request, paths, auth, handle);
    respond(request, answered);
}

/// Answers `request` with `answered`, as JSON, under its status.
pub(crate) fn respond<A: Serialize + Outcome>(
    request: tiny_http::Request,
    answered: Result<A, Refusal>,
) {
    let (status, body) = match answered {
        Ok(answer) => (answer.http_status(), serde_json::to_string(&answer)),
        Err(refusal) => {
            let refused = Refused::from(refusal);
            (refused.http_status(), serde_json::to_string(&refused))
        }
    };
    let json = tiny_http::Header::from_bytes("Content-Type", JSON).expect("a header of ASCII");
    let response = tiny_http::Response::from_string(body.unwrap_or_default())
        .with_status_code(status)
        .with_header(json);
    // A client that left has no one to answer.
    let _ = request.respond(response);
}

/// The answer to `request`, or why it is refused.
fn served<Au: Authenticator, Q: DeserializeOwned, A>(
    request: &mut tiny_http::Request,
    paths: &[String],
    auth: &Au,
    handle: &dyn Fn(&Au::Identity, Q) -> A,
) -> Result<A, Refusal> {
    route(request.method().as_str(), request.url(), paths)?;
    let caller = caller(auth, request)?;
    let mut body = String::new();
    request
        .as_reader()
        .read_to_string(&mut body)
        .map_err(bad_request)?;
    let request = serde_json::from_str(&body).map_err(bad_request)?;
    Ok(handle(&caller, request))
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
    call_with(server, path, request, &[])
}

/// Carries `request` as [`call`] does, with `headers` besides, such as
/// `("Authorization", "Bearer <token>")` to a guarded server.
pub fn call_with<Q: Serialize, A: DeserializeOwned>(
    server: &str,
    path: &str,
    request: &Q,
    headers: &[(&str, &str)],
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
    let mut post = agent.post(&url).header("Content-Type", JSON);
    for (name, value) in headers {
        post = post.header(*name, *value);
    }
    let mut response = post
        .send(serde_json::to_string(request).unwrap_or_default())
        .map_err(unreachable)?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    serde_json::from_str(&body).map_err(|error| Refusal::BadAnswer {
        status,
        message: format!("{error}: {body}"),
    })
}

/// The schema of a refused answer of the tool: the runtime's [`Refused`],
/// each fault's code one of the runtime's codes or of `own`.
fn refusal_schema(own: &[Entry]) -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
    });
    let mut refusal = Refused::json_schema(&mut settings.into_generator()).to_value();
    let code = "/properties/faults/items/properties/code";
    if let Some(Value::Object(schema)) = refusal.pointer_mut(code)
        && let Value::Object(codes) = code_schema(own).to_value()
    {
        schema.extend(codes);
    }
    refusal
}
