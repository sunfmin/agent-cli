//! A tool's `handle` over HTTP (`agent-cli help serve`): [`Server`] serves
//! it, [`call`] carries a `Request` to it, [`Api`] names its paths. The
//! bodies are the tool's `Request` and `Answer` themselves, as JSON, and the
//! status is the answer's ([`Outcome::http_status`]); a command with a file
//! parameter ([`crate::file`]) is sent as `multipart/form-data`, the
//! `Request` one part and each file another, each at most its limit. A server on an
//! address that is not loopback is [`Server::guarded`] by the tool's
//! [`Authenticator`], whose answer, the caller's identity, `handle` takes
//! beside the `Request` ([`Server::run_as`]). With `stream`, a
//! stream command's path is served by [`Server::run_streams`] and called by
//! [`crate::stream::call`].

use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    io::Write,
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use clap::{ArgMatches, Command};
use schemars::{
    JsonSchema, Schema,
    generate::SchemaSettings,
    transform::{Transform, transform_subschemas},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use signal_hook::consts::SIGTERM;

mod bodies;
mod guarded;
mod http;
mod pages;

pub use guarded::Scheme;
pub(crate) use http::Request;
pub use pages::{Page, Reply};

#[cfg(feature = "stream")]
use crate::stream::Events;
use crate::{
    Entry, FORWARDED_FOR, HEALTHZ, JSON, METHOD, MULTIPART, NDJSON, Network, OCTETS, Outcome,
    READYZ, REQUEST_ID, REQUEST_MAX, REQUEST_PART, Refusal, Refused, api_item, client_ip,
    code_schema, file, listen, multipart, path_of, route,
};

/// The tool's HTTP API: one path per command of its clap tree.
#[derive(Clone)]
pub struct Api {
    /// The tool's name, version and the first line of its help, as
    /// `help openapi` names it.
    info: Value,
    /// Each command, in the tree's order.
    commands: Vec<Operation>,
    /// The paths of the stream commands.
    streams: Vec<String>,
    /// The most bytes a file may be.
    file_limit: u64,
    /// The file parameters given more than once, each with the most times
    /// it may be: any other is given at most once.
    repeats: Vec<(String, usize)>,
    /// The most bytes a body's files may be together, when the tool says.
    files_together: Option<u64>,
    /// The credentials its server takes, and the paths it opens to anyone:
    /// none unless it is [`Api::guarded`].
    security: guarded::Security,
}

/// One command of the API.
#[derive(Clone)]
struct Operation {
    path: String,
    /// The first line of its help.
    line: String,
    /// The names of its file parameters, each its part's.
    files: Vec<String>,
    /// Those of them it cannot run without.
    required: Vec<String>,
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
            file_limit: REQUEST_MAX,
            repeats: Vec::new(),
            files_together: None,
            security: guarded::Security::default(),
        }
    }

    /// The same API, a file at most `limit` bytes, the tool's own limit,
    /// the one its local build reads a file with ([`file::FileArg::read`]);
    /// 1 MiB unless it says. A server refuses a larger one `too_large`, 413,
    /// as soon as it has read past it.
    pub fn files_up_to(mut self, limit: u64) -> Api {
        self.file_limit = limit;
        self
    }

    /// The same API, the file parameter `part` (`screenshot` of
    /// `--screenshot`, a `Vec<FileArg>`) given up to `times` times, each
    /// time a part of that name; a server refuses one more `bad_request`,
    /// and its body's bound counts each, a whole file's limit for each
    /// time: [`Api::files_together_up_to`] bounds them together.
    pub fn repeating(mut self, part: &str, times: usize) -> Api {
        self.repeats.push((part.to_owned(), times));
        self
    }

    /// The same API, the files of a body at most `limit` bytes together,
    /// apart from each file's [`Api::files_up_to`]: a body's bound is the
    /// least of it and every part's limit summed, and a server refuses a
    /// body whose files pass it `too_large`, 413, as soon as it has read
    /// past it. A server holds it; the local build reads each file alone.
    pub fn files_together_up_to(mut self, limit: u64) -> Api {
        self.files_together = Some(limit);
        self
    }

    /// The same API, the commands at `paths` streams (`/note/count`; with
    /// jobs `/job/follow`): [`Server::run_streams`] serves them as such and
    /// `help api` says so.
    pub fn streams(mut self, paths: &[&str]) -> Api {
        self.streams = paths.iter().map(|path| (*path).to_owned()).collect();
        self
    }

    /// The same API, its server guarded by an authenticator that takes any
    /// of `schemes`, the commands at `open` (`/health`) and those the
    /// schemes open themselves taking none, as the authenticator's own
    /// [`Authenticator::open`] says: `help openapi` declares each scheme,
    /// gives each other operation `security`, and with operators names the
    /// least role each command needs.
    pub fn guarded(mut self, schemes: &[Scheme], open: &[&str]) -> Api {
        self.security = guarded::Security::new(schemes, open);
        self
    }

    /// Whether the command at `path` is a stream.
    pub fn is_stream(&self, path: &str) -> bool {
        self.streams.iter().any(|stream| stream == path)
    }

    /// Every command's path.
    pub fn paths(&self) -> Vec<String> {
        self.commands
            .iter()
            .map(|operation| operation.path.clone())
            .collect()
    }

    /// The file parameters of the command at `path`.
    fn files(&self, path: &str) -> &[String] {
        self.commands
            .iter()
            .find(|operation| operation.path == path)
            .map_or(&[], |operation| &operation.files)
    }

    /// The parts a body of the command at `path` may hold: each file
    /// parameter's name, once for each time it may be given.
    fn parts(&self, path: &str) -> Vec<String> {
        let mut parts = Vec::new();
        for part in self.files(path) {
            for _ in 0..self.times(part) {
                parts.push(part.clone());
            }
        }
        parts
    }

    /// How many times the file parameter `part` may be given.
    fn times(&self, part: &str) -> usize {
        self.repeats
            .iter()
            .find(|(repeated, _)| repeated == part)
            .map_or(1, |(_, times)| *times)
    }

    /// `<name> help openapi`: the same paths as an OpenAPI 3.1 document. Its
    /// schemas are derived by `schemars` from the tool's types, `Q` its
    /// `Request` and `A` its `Answer`: each command's operation, its id the
    /// path and its summary the line, takes its command's part of `Q` and
    /// answers an `A`, and
    /// any status from 400 up a `Refusal`, the runtime's refused shape, its
    /// codes the runtime's and then `own`, the tool's refusal table. A
    /// stream's bodies are NDJSON: that part as the first line, then its
    /// input; its events, then the `A` as the last line. A command with a
    /// file parameter takes `multipart/form-data`: that part as the part
    /// `request`, each file the part its parameter names. A command's part
    /// is the variant of `Q` its path names, by its `command` and `verb`
    /// tags (`bodies::Variants::at`), a schema of its own titled with the
    /// command's words; a path whose variant is not found takes the whole
    /// `Q`, which stays among the schemas, the union of them.
    /// A schema `schemars` derives as the boolean `true` (a field of any
    /// JSON) is written `{}`, the same schema: a client generator
    /// (swift-openapi-generator) refuses the document for a boolean one.
    /// A [`Api::guarded`] API declares its credentials, and each command
    /// not open takes one of them, with operators naming the role it needs.
    pub fn openapi<Q: JsonSchema, A: JsonSchema>(&self, own: &[Entry]) -> Value {
        let settings = SchemaSettings::draft2020_12()
            .with(|settings| {
                settings.definitions_path = "/components/schemas".into();
                settings.meta_schema = None;
            })
            .with_transform(AnyAsEmpty);
        let mut generator = settings.into_generator();
        let request = generator.subschema_for::<Q>().to_value();
        let answer = generator.subschema_for::<A>();
        let mut schemas = generator.take_definitions(true);
        schemas.insert("Refusal".to_owned(), refusal_schema(own));
        let variants = bodies::Variants::of(&request, &schemas);
        let refused = json!({
            "description": "The command was refused.",
            "content": { JSON: { "schema": { "$ref": "#/components/schemas/Refusal" } } },
        });
        let mut paths = Map::new();
        for Operation {
            path,
            line,
            files,
            required,
        } in &self.commands
        {
            let content = if self.is_stream(path) { NDJSON } else { JSON };
            let variant = variants.at(path);
            let sample = variant.and_then(|variant| bodies::sample(variant, &schemas));
            let request = match variant {
                Some(variant) => {
                    let name = bodies::name(path, &schemas);
                    let mut variant = variant.clone();
                    variant.insert("title".to_owned(), json!(bodies::title(path)));
                    schemas.insert(name.clone(), Value::Object(variant));
                    json!({ "$ref": format!("#/components/schemas/{name}") })
                }
                None => request.clone(),
            };
            let body = if files.is_empty() {
                json!({ content: { "schema": request } })
            } else {
                self.multipart(&request, files, required)
            };
            let mut operation = json!({
                "operationId": path,
                "summary": line,
                "requestBody": { "required": true, "content": body },
                "responses": {
                    "200": {
                        "description": "The command's answer.",
                        "content": { content: { "schema": answer } },
                    },
                    "4XX": refused,
                    "5XX": refused,
                },
            });
            self.security
                .secure(path, sample.as_ref(), files, &mut operation);
            paths.insert(path.clone(), json!({ METHOD.to_lowercase(): operation }));
        }
        let mut components = json!({ "schemas": schemas });
        if let Some(schemes) = self.security.schemes() {
            components["securitySchemes"] = schemes;
        }
        json!({
            "openapi": "3.1.0",
            "info": self.info,
            "paths": paths,
            "components": components,
        })
    }

    /// The request body of a command whose file parameters are `files`, of
    /// which `required` it cannot run without: `request`, the `Request` as
    /// JSON, and each file, its bytes.
    fn multipart(&self, request: &impl Serialize, files: &[String], required: &[String]) -> Value {
        let mut properties = Map::new();
        properties.insert(REQUEST_PART.to_owned(), json!(request));
        for part in files {
            let times = self.times(part);
            let description = format!(
                "The file of --{part}, at most {} bytes; its part's filename and Content-Type are the file's.",
                self.file_limit
            );
            let file = json!({ "type": "string", "contentMediaType": OCTETS });
            let schema = if times > 1 {
                let description =
                    format!("{description} Up to {times} parts of this name, one for each file.");
                json!({ "type": "array", "items": file, "maxItems": times, "description": description })
            } else {
                let mut file = file;
                file["description"] = json!(description);
                file
            };
            properties.insert(part.clone(), schema);
        }
        let required: Vec<&str> = std::iter::once(REQUEST_PART)
            .chain(required.iter().map(String::as_str))
            .collect();
        let mut schema =
            json!({ "type": "object", "required": required, "properties": properties });
        if let Some(limit) = self.files_together {
            schema["description"] = json!(format!(
                "The body's files are at most {limit} bytes together."
            ));
        }
        json!({ MULTIPART: {
            "schema": schema,
            "encoding": { REQUEST_PART: { "contentType": JSON } },
        } })
    }

    /// `<name> help api`: a Markdown list, one item per command, its method
    /// and path, then its line.
    pub fn markdown(&self) -> String {
        let mut markdown = String::new();
        for Operation { path, line, .. } in &self.commands {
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
    commands: &mut Vec<Operation>,
) {
    let path = path_of(names);
    if local.contains(&path.trim_start_matches('/')) {
        return;
    }
    if !command.has_subcommands() {
        let about = command.get_about().map(ToString::to_string);
        let line = about.as_deref().and_then(|about| about.lines().next());
        let files: Vec<_> = command
            .get_arguments()
            .filter(|arg| file::is_file_arg(arg))
            .collect();
        let named = |arg: &&clap::Arg| arg.get_id().to_string();
        commands.push(Operation {
            path,
            line: line.unwrap_or_default().to_owned(),
            files: files.iter().map(named).collect(),
            required: files
                .iter()
                .filter(|arg| arg.is_required_set())
                .map(named)
                .collect(),
        });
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
pub struct Headers<'a>(&'a [(String, String)]);

impl Headers<'_> {
    /// The value of the header `name`, its case ignored.
    pub fn get(&self, name: &str) -> Option<&str> {
        let header = self
            .0
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))?;
        Some(header.1.as_str())
    }

    /// Every value of the header `name`, its case ignored, joined by
    /// commas, as a list header such as `X-Forwarded-For` reads.
    fn all(&self, name: &str) -> Option<String> {
        let values: Vec<&str> = self
            .0
            .iter()
            .filter(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
            .collect();
        (!values.is_empty()).then(|| values.join(","))
    }

    /// The token of `Authorization: Bearer <token>`.
    pub fn bearer(&self) -> Option<&str> {
        self.get("Authorization")?.strip_prefix("Bearer ")
    }
}

/// What `handle` takes of a request beside its `Request`: who calls, as the
/// tool's [`Authenticator`] says, from where, and the request's id.
#[derive(Clone, Debug)]
pub struct Call<I> {
    /// The caller's identity, the authenticator's answer.
    pub identity: I,
    /// The client's address: the peer's, or, when the peer is one of the
    /// server's trusted proxies ([`Server::trusting`]), the one its
    /// `X-Forwarded-For` names.
    pub client: IpAddr,
    /// The request's id: its `X-Request-Id`, or one the server made up. Its
    /// log line and its answer's `X-Request-Id` carry it.
    pub request_id: String,
    /// The command's path, `/<command>/<subcommand>`, as [`Api::path`]
    /// names it; a [`Page`]'s target.
    pub path: String,
}

/// How long a server sent SIGTERM waits for the requests it is answering
/// before it returns, unless [`Server::drain_within`] says: under the 30 s
/// a container is given to stop before it is killed.
pub const DRAIN: Duration = Duration::from_secs(20);

/// How often a server looks whether it was sent SIGTERM while no request
/// comes.
const POLL: Duration = Duration::from_millis(50);

/// What answers whether a server is ready: `Ok` when its store answers.
type Ready = dyn Fn() -> Result<(), Refusal> + Send + Sync;

/// A tool's server, listening, `Au` its authenticator.
pub struct Server<Au: Authenticator = Loopback> {
    listener: TcpListener,
    auth: Arc<Au>,
    pages: Option<Arc<pages::Handler<Au::Identity>>>,
    trusted: Vec<Network>,
    ready: Arc<Ready>,
    drain: Duration,
}

impl Server {
    /// Listens on `listen`, an IP address and a port, which must be loopback
    /// (`not_loopback` otherwise); port 0 takes a free one.
    pub fn bind(listen_on: &str) -> Result<Server, Refusal> {
        Server::listening(listen_on, false, Loopback)
    }

    /// Answers each request with `handle`, on a thread of its own, until it
    /// is sent SIGTERM ([`Server::run_as`]): a `POST` to one of `api`'s
    /// paths whose body is a `Request` is answered with the `Answer` and its
    /// status; anything else with the refusal (`unknown_path`,
    /// `bad_request`).
    pub fn run<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(Q) -> A + Send + Sync + 'static,
    {
        self.run_as(api, move |_: &Call<()>, query| handle(query));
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
        self.run_streams_as(api, move |_: &Call<()>, query, input, events| {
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
        let listener = TcpListener::bind(address).map_err(|error| Refusal::ListenFailed {
            listen: listen_on.to_owned(),
            message: error.to_string(),
        })?;
        Ok(Server {
            listener,
            auth: Arc::new(auth),
            pages: None,
            trusted: Vec::new(),
            ready: Arc::new(|| Ok(())),
            drain: DRAIN,
        })
    }

    /// The same server, `proxies` its trusted proxies, each an address or
    /// a network (`10.0.0.0/8`): a request from one has its client's
    /// address read from `X-Forwarded-For` ([`Call::client`]); from any
    /// other address the header is ignored. `bad_proxy` names one that is
    /// neither.
    pub fn trusting<P: AsRef<str>>(
        mut self,
        proxies: impl IntoIterator<Item = P>,
    ) -> Result<Server<Au>, Refusal> {
        for proxy in proxies {
            self.trusted.push(Network::parse(proxy.as_ref())?);
        }
        Ok(self)
    }

    /// The same server, ready, as `GET /readyz` answers, only while `ready`
    /// answers `Ok`, such as while its store opens; its refusal's message
    /// is `not_ready`'s. Without it, a server is ready until it drains.
    pub fn ready_when(
        mut self,
        ready: impl Fn() -> Result<(), Refusal> + Send + Sync + 'static,
    ) -> Server<Au> {
        self.ready = Arc::new(ready);
        self
    }

    /// The same server, waiting at most `bound` for the requests it is
    /// answering once it is sent SIGTERM ([`DRAIN`] unless it says).
    pub fn drain_within(mut self, bound: Duration) -> Server<Au> {
        self.drain = bound;
        self
    }

    /// The same server, answering with `handle` each request that is not a
    /// command's `POST`, a health check or a stream (a page's `GET` or
    /// `HEAD`, a form's `POST`): `handle` takes the [`Call`], its caller
    /// the authenticator's answer as a command's is, and the [`Page`], and
    /// answers a [`Reply`]. Without it, such a request is `unknown_path`.
    pub fn pages(
        mut self,
        handle: impl Fn(&Call<Au::Identity>, &mut Page<'_>) -> Reply + Send + Sync + 'static,
    ) -> Server<Au> {
        self.pages = Some(Arc::new(handle));
        self
    }

    /// The address it listens on, its port chosen.
    pub fn address(&self) -> SocketAddr {
        self.listener
            .local_addr()
            .expect("a bound listener has an address")
    }

    /// Answers as [`Server::run`] does, `handle` taking the [`Call`], the
    /// caller's identity among it, beside the `Request`; a caller the
    /// authenticator refuses is answered its refusal, and `handle` is not
    /// called. `GET /healthz` and `GET /readyz` are answered for a load
    /// balancer, never authenticated. Every answer carries the request's
    /// id in `X-Request-Id`, and every command's request is logged, one
    /// JSON line on stderr. Sent SIGTERM, it takes no new connection,
    /// answers `/readyz` `not_ready`, and returns once every request it is
    /// answering is answered, or its drain's bound has passed.
    pub fn run_as<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(&Call<Au::Identity>, Q) -> A + Send + Sync + 'static,
    {
        let api = api.clone();
        self.each(api.paths(), move |auth, mut request, seen| {
            let answered = served(&mut request, &api, auth, seen, &handle);
            respond(request, answered, &seen.request_id)
        });
    }

    /// Answers as [`Server::run_streams`] does, `handle` taking the
    /// [`Call`] as [`Server::run_as`]'s does.
    #[cfg(feature = "stream")]
    pub fn run_streams_as<Q, A, H>(self, api: &Api, handle: H)
    where
        Q: DeserializeOwned,
        A: Serialize + Outcome,
        H: Fn(&Call<Au::Identity>, Q, &mut dyn std::io::BufRead, &mut Events<'_>) -> A
            + Send
            + Sync
            + 'static,
    {
        let api = api.clone();
        self.each(api.paths(), move |auth, mut request, seen| {
            let id = &seen.request_id;
            let stream = route(request.method(), request.url(), &api.paths()).is_ok()
                && api.is_stream(request.url());
            if !stream {
                let quiet = |call: &Call<Au::Identity>, query| {
                    handle(
                        call,
                        query,
                        &mut std::io::empty(),
                        &mut Events::to(&mut std::io::sink()),
                    )
                };
                let answered = served(&mut request, &api, auth, seen, &quiet);
                return respond(request, answered, id);
            }
            match caller(auth, &request) {
                Ok(identity) => {
                    let call = seen.of(identity);
                    crate::stream::serve(request, id, &|query, input, events| {
                        handle(&call, query, input, events)
                    })
                }
                Err(refusal) => respond::<A>(request, Err(refusal), id),
            }
        });
    }

    /// Answers each connection on a thread of its own, each request to one
    /// of the commands' `paths` with `serve`, which answers the status it
    /// answered; the load balancer's paths it answers itself, and any other
    /// request its pages, when it has them. Returns once it is sent SIGTERM
    /// and has drained.
    fn each<F>(self, paths: Vec<String>, serve: F)
    where
        F: Fn(&Au, Request<'_>, &Call<()>) -> u16 + Send + Sync + 'static,
    {
        let Server {
            listener,
            auth,
            pages,
            trusted,
            ready,
            drain,
        } = self;
        let (serve, trusted, paths) = (Arc::new(serve), Arc::new(trusted), Arc::new(paths));
        let draining = Arc::new(AtomicBool::new(false));
        // Without the handler SIGTERM still ends the process, at once.
        let handler = signal_hook::flag::register(SIGTERM, Arc::clone(&draining)).ok();
        let answering = Arc::new(AtomicUsize::new(0));
        let woken = wake_on(&listener, &draining);
        while !draining.load(Ordering::SeqCst) {
            let Ok((stream, peer)) = listener.accept() else {
                // Out of descriptors, say: a moment for one to be freed.
                thread::sleep(POLL);
                continue;
            };
            let (serve, auth, trusted) = (Arc::clone(&serve), Arc::clone(&auth), trusted.clone());
            let (pages, paths) = (pages.clone(), Arc::clone(&paths));
            let (ready, draining) = (Arc::clone(&ready), Arc::clone(&draining));
            let answering = Arc::clone(&answering);
            thread::spawn(move || {
                http::connection(&stream, peer, &draining, POLL, |request| {
                    let _answered = Answering::one(&answering);
                    let since = Instant::now();
                    let seen = seen(&request, &trusted);
                    if let Some((status, body)) = probe(&request, &draining, &*ready) {
                        return respond_with(request, status, body, &seen.request_id);
                    }
                    let (method, path) = (request.method().to_owned(), request.url().to_owned());
                    let status = match &pages {
                        Some(pages) if route(&method, &path, &paths).is_err() => {
                            pages::answer(&**pages, &*auth, request, &seen)
                        }
                        _ => serve(&auth, request, &seen),
                    };
                    log(&seen, &method, &path, status, since);
                });
            });
        }
        // Draining: `/readyz` says so, and each connection waiting for its
        // next request ends.
        draining.store(true, Ordering::SeqCst);
        // Dropped, it closes its listener: a new connection is refused.
        drop(listener);
        let _ = woken.join();
        if let Some(handler) = handler {
            signal_hook::low_level::unregister(handler);
        }
        let deadline = Instant::now() + drain;
        while answering.load(Ordering::SeqCst) > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A thread that, once `draining` is set, connects to `listener` once, so
/// that its `accept` returns and its server sees it is draining.
fn wake_on(listener: &TcpListener, draining: &Arc<AtomicBool>) -> thread::JoinHandle<()> {
    let mut address = listener
        .local_addr()
        .expect("a bound listener has an address");
    if address.ip().is_unspecified() {
        address.set_ip(match address {
            SocketAddr::V4(_) => IpAddr::from([127, 0, 0, 1]),
            SocketAddr::V6(_) => IpAddr::from(std::net::Ipv6Addr::LOCALHOST),
        });
    }
    let draining = Arc::clone(draining);
    thread::spawn(move || {
        while !draining.load(Ordering::SeqCst) {
            thread::sleep(POLL);
        }
        let _ = TcpStream::connect_timeout(&address, POLL);
    })
}

/// One request being answered, counted while it lives.
struct Answering(Arc<AtomicUsize>);

impl Answering {
    /// Counts one more request in `count`.
    fn one(count: &Arc<AtomicUsize>) -> Answering {
        count.fetch_add(1, Ordering::SeqCst);
        Answering(Arc::clone(count))
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Call<()> {
    /// The same call, its identity `identity`.
    fn of<I>(&self, identity: I) -> Call<I> {
        Call {
            identity,
            client: self.client,
            request_id: self.request_id.clone(),
            path: self.path.clone(),
        }
    }
}

/// What the server reads of `request` before its command: its client, its
/// peer unless that is one of `trusted`, and its id.
fn seen(request: &Request<'_>, trusted: &[Network]) -> Call<()> {
    let headers = Headers(request.headers());
    let peer = request.peer().ip();
    let forwarded = headers.all(FORWARDED_FOR);
    let request_id = agent_cli_runtime_pure::request_id(headers.get(REQUEST_ID))
        .map_or_else(fresh_id, str::to_owned);
    Call {
        identity: (),
        client: client_ip(peer, forwarded.as_deref(), trusted),
        request_id,
        path: request.url().to_owned(),
    }
}

/// A request id no other request has: 128 random bits, in hex.
fn fresh_id() -> String {
    let random = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", random(), random())
}

/// The answer to a load balancer's `GET` of [`HEALTHZ`] or [`READYZ`], its
/// status and body; none for any other request.
fn probe(request: &Request<'_>, draining: &AtomicBool, ready: &Ready) -> Option<(u16, String)> {
    if request.method() != "GET" {
        return None;
    }
    let readiness = match request.url() {
        HEALTHZ => return Some((200, json!({ "live": true }).to_string())),
        READYZ if draining.load(Ordering::SeqCst) => {
            Err("it is draining, having been sent SIGTERM".to_owned())
        }
        READYZ => ready().map_err(|refusal| refusal.message()),
        _ => return None,
    };
    Some(match readiness {
        Ok(()) => (200, json!({ "ready": true }).to_string()),
        Err(message) => {
            let refused = Refused::from(Refusal::NotReady { message });
            let body = serde_json::to_string(&refused).unwrap_or_default();
            (refused.http_status(), body)
        }
    })
}

/// Logs a command's request, one JSON line on stderr: its id, client,
/// method, path, status and how long it took.
fn log(seen: &Call<()>, method: &str, path: &str, status: u16, since: Instant) {
    let line = json!({
        "request_id": seen.request_id,
        "client": seen.client.to_string(),
        "method": method,
        "path": path,
        "status": status,
        "ms": since.elapsed().as_millis(),
    });
    // One write, so no other process's line lands inside it; a log that
    // cannot be written stops no request.
    let line = format!("{line}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Who sends `request`: anyone, to an open path, its query aside, or whom
/// `auth` answers.
fn caller<Au: Authenticator>(auth: &Au, request: &Request<'_>) -> Result<Au::Identity, Refusal> {
    if auth.open().contains(&pages::path_of(request.url())) {
        return Ok(auth.anyone());
    }
    auth.authenticate(&Headers(request.headers()))
}

/// Answers `request` with `answered`, as JSON, under its status, its id
/// `request_id`: the status.
pub(crate) fn respond<A: Serialize + Outcome>(
    request: Request<'_>,
    answered: Result<A, Refusal>,
    request_id: &str,
) -> u16 {
    let (status, body) = match answered {
        Ok(answer) => (answer.http_status(), serde_json::to_string(&answer)),
        Err(refusal) => {
            let refused = Refused::from(refusal);
            (refused.http_status(), serde_json::to_string(&refused))
        }
    };
    respond_with(request, status, body.unwrap_or_default(), request_id);
    status
}

/// Answers `request` with the JSON `body` under `status`, its id
/// `request_id`.
fn respond_with(request: Request<'_>, status: u16, body: String, request_id: &str) {
    let headers = [("Content-Type", JSON), (REQUEST_ID, request_id)];
    request.respond(status, &headers, body.as_bytes());
}

/// The answer to `request`, or why it is refused: its body is read only
/// once its path and its caller are known, a chunk at a time, no further
/// than its limit.
fn served<Au: Authenticator, Q: DeserializeOwned, A>(
    request: &mut Request<'_>,
    api: &Api,
    auth: &Au,
    seen: &Call<()>,
    handle: &dyn Fn(&Call<Au::Identity>, Q) -> A,
) -> Result<A, Refusal> {
    route(request.method(), request.url(), &api.paths())?;
    let call = seen.of(caller(auth, request)?);
    let content_type = Headers(request.headers())
        .get("Content-Type")
        .map(str::to_owned);
    let (length, files) = (request.body_length(), api.parts(request.url()));
    let (json, parts) = multipart::read(
        request.body(),
        content_type.as_deref(),
        length,
        &files,
        api.file_limit,
        api.files_together.unwrap_or(u64::MAX),
    )?;
    let request = file::receiving(parts, || serde_json::from_slice(&json)).map_err(bad_request)?;
    Ok(handle(&call, request))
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
    let (json, files) = file::sending(|| serde_json::to_vec(request));
    let json = json.map_err(bad_request)?;
    let (content_type, body) = if files.is_empty() {
        (JSON.to_owned(), json)
    } else {
        multipart::body(&json, &files)
    };
    let mut post = agent.post(&url).header("Content-Type", &content_type);
    for (name, value) in headers {
        post = post.header(*name, *value);
    }
    let mut response = post.send(&body[..]).map_err(unreachable)?;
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

/// Writes each boolean schema `true` as `{}`, the schema it means, which a
/// client generator reads where it refuses a boolean.
#[derive(Clone)]
struct AnyAsEmpty;

impl Transform for AnyAsEmpty {
    fn transform(&mut self, schema: &mut Schema) {
        if schema.as_bool() == Some(true) {
            *schema = Schema::default();
        }
        transform_subschemas(self, schema);
    }
}
