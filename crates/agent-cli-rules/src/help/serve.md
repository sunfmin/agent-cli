A tool with `serve` builds as one, two or three binaries of one name: local, server and client, chosen by cargo features of its one binary crate.

## Builds

- `local`, the default: `handle` and the database in the process.
- `serve`: adds `<name> serve`; needs `local`, since it serves the `handle` in the process.
- `remote`: an HTTP client to a server's `handle`, chosen by `--server <url>` or the environment variable `<NAME>_SERVER`.
- The builds: all-in-one, `local,serve,remote`; a server, `serve`; a client, `--no-default-features --features remote`, which has no `rusqlite` and no `handle` crate in it.
- Each build's binary has the tool's one name. A release ships the all-in-one build ([release](help:release)).

## HTTP

- HTTP/1.1 and JSON. Each command has one path, derived from clap's command tree: `POST /<command>/<subcommand>`. The request body is the `Request`, the response body the `Answer`, and the status is derived from the refusal as the exit code is ([handle](help:handle)).
- The body is the tool's whole `Request` as serde writes it, not the subcommand's arguments alone. The skeleton's `Request` is tagged `"command"` and a group's command (`SessionCommand`, `JobCommand`) `"verb"`, both snake_case, each argument a field of its own name, as the session commands' bodies show ([sessions](help:sessions)). A `--dry-run` left out is false. A client in another language writes that JSON; `help openapi` gives each body's schema.
- The path routes and authenticates; the body alone says which command `handle` runs, and nothing checks one against the other. An unknown path is refused `unknown_path` (404), a body that is not a `Request` `bad_request` (400). A caller of an open path is `anyone()` whatever its body names, so `handle` decides from `call.identity`, never from the path it was sent to; `call.path` is the path.
- `tiny_http` serves and `ureq` calls: no async runtime, no `tokio`. A request is served by `std::thread`.
- `<name> help api`, made from the same help, lists every path with its command's line. `<name> help openapi` answers the same paths as an OpenAPI 3.1 document, for a client generator: its schemas are derived by `schemars` from the `Request` and `Answer` types of the tool's pure crate, each operation takes the `Request` and answers the `Answer`, and a status from 400 up answers the refused shape, its fault codes the runtime's and the tool's. Both are derived, from the clap tree and the types, each time they are asked for: the OpenAPI document is not a second home of the API, and nothing keeps it by hand.

## A tool made by hand

A tool `agent-cli new` did not make (`agent-cli add serve` answers `no_skeleton`) wires `serve` into its binary crate by hand, as the skeleton's binary does:

- Its features, under `[features]` of the binary crate's `Cargo.toml`, the builds above: `default = ["local"]`, `local = ["dep:<name>-service"]`, `serve = ["local", "agent-cli-runtime/serve"]` and `remote = ["agent-cli-runtime/serve"]`. So that no build lacks a transport, its `lib.rs` says `#[cfg(not(any(feature = "local", feature = "remote")))] compile_error!("no transport: build with the feature `local` or `remote`");`.
- The `Request` and `Answer` of its pure crate derive serde's `Serialize` and `Deserialize`, and `schemars::JsonSchema` for `help openapi`. The `Answer` implements `agent_cli_runtime::Outcome`, its exit code and the HTTP status a server answers it with, and `From<agent_cli_runtime::Refusal>`, for a call refused before `handle` answers.
- The `Request` is a type of its own, never the clap enum: agent-help's shared flags (`agent_help::DryRun`, `All`, `DbUrl`) carry no serde. The binary takes each apart into a plain field, `Command::Add { text, dry_run: agent_help::DryRun { dry_run } } => Request::Add { text, dry_run }`. Read from `ArgMatches`, a flattened `DryRun`'s id is `agent_help::dry_run`.
- The API, one function: `Api::new(&Cli::command(), &["help", "serve"])`. Its second argument names the commands the binary answers itself, never served, each a path without its leading `/`: `help`, `serve`, with jobs `job/run`, or a command of the tool's own such as `db/import`.
- The client: `serve::call(server, &Api::path(&matches), &request)`, `matches` what clap parsed; it answers the `Answer` or the refusal. With no `--server`, the binary calls `handle` in the process.
- The server: `Server::bind(&listen)`, then `server.run(&api(), handle)`; with an authenticator, `Server::guarded` and `run_as`, as Auth below says.
- `help api` answers `api().markdown()`, and `help openapi` `api().openapi::<Request, Answer>(own)`, `own` the entries of the tool's refusal table.

## Files

- A command that takes a file, such as a photo, has a file parameter: a field of type `agent_cli_runtime::file::FileArg` in its clap command (`#[arg(long)] photo: FileArg`, the runtime's feature `files`, which `serve` brings). Its `Request` holds the `agent_cli_runtime::File` the binary reads from it, `photo.read(LIMIT)`: the bytes, the file's name and its content type, which `handle` takes the same however the command came.
- Locally it is a path, `--photo <path>`. Over HTTP the body is `multipart/form-data`: the part `request` is the `Request` as JSON, in which the file is the name of its part, and the part `photo`, named as the parameter is, holds the file, its `filename` and `Content-Type` the file's. `serve::call` sends it so; `help openapi` describes the command so.
- A file parameter given several times, `--screenshot a.png --screenshot b.png`, is a `Vec<FileArg>`: a part of its name for each file, in order. Its `Api` says how many it takes, `repeating("screenshot", 5)`; a server refuses one more `bad_request`, and `help openapi` describes the part as an array. Each time it may be given adds a whole file's limit to the body's bound: `repeating("image", 1000)` with `files_up_to(256 MiB)` lets a body be 1000 × 256 MiB.
- A server bounds a body: 1 MiB for the `Request`'s JSON, and for its files the least of each part's limit summed, a part once for each time it may be given, and the tool's bound of them together, `files_together_up_to(BYTES)`, none unless it says. A body whose files pass that bound is refused `too_large` (413), as soon as the server has read past it, or before a byte when the body's length says so; `help openapi` gives the bound in the body's description. Locally each file is read alone, against its own limit.
- The tool declares how large a file may be once, a constant of its core: the binary reads with it, and its `Api` takes it, `files_up_to(LIMIT)`, 1 MiB unless it says. A larger file is refused `too_large` (413): locally before it is read, served as soon as the server has read past the limit, or before a byte when the body's length says so. The `Request`'s JSON is at most 1 MiB.
- A stream or a job takes no file: a stream's input is its upload, and a job's request is kept in its store.

## Listening

- `serve` listens on `127.0.0.1` by default, without auth: `Server::bind` refuses any other address (`not_loopback`).
- A tool serves another machine only with an authenticator, and only once its own decision record decides its auth: how a caller logs in, and how its credential is issued and kept. No tool serves another machine without one.

## Auth

- The tool's core defines its caller's identity, a type of its own (an enum such as `Anyone`, `Operator`, `User(id)`), and `handle` takes it beside the `Request`: `handle(&caller, request)`. Whether a caller may do a command is `handle`'s to answer, from it.
- Its effect crate implements `agent_cli_runtime::serve::Authenticator`: `authenticate` reads the request's `Headers` (`bearer()` is the token of `Authorization: Bearer <token>`) and answers the identity or a refusal, `no_credential`, `bad_credential` or `credential_expired` (401), or `forbidden` (403); the status derives from the refusal, as every refusal's does. `open` lists the paths of the commands any caller may call, such as a health check and the login itself: they are never authenticated, and `handle` takes `anyone()`.
- `Server::guarded(listen, authenticator)` listens on any address, `0.0.0.0` too, and `run_as` (`run_streams_as` with streams) answers each request with `handle` and its `serve::Call`: `call.identity`, the caller's identity, `call.client`, the client's address, and `call.request_id`; a refused caller is answered its refusal, and `handle` is not called.
- A command run in the process, with no HTTP, has no request to authenticate: the tool passes `handle` the identity its help names for a local run, such as the machine's operator.
- A tool whose users log in takes `session`: its login issues sessions, and `Sessions::bearer` is its authenticator, ready made ([sessions](help:sessions)).
- A tool run by a back office takes `operators`: each operator's credential and role, `Operators::guard` its authenticator, ready made, an audit of every write, and a plan before every irreversible command ([operators](help:operators)).
- The client sends its credential with `serve::call_with(server, path, &request, &[("Authorization", "Bearer <token>")])`.

## Behind a load balancer

A tool scaled out runs as many `serve` processes behind a load balancer, each stateless, its data in the Postgres store ([database](help:database)).

- HTTPS ends at the load balancer: `serve` speaks plain HTTP and has no TLS. It listens where only the load balancer reaches it.
- The client's address: `Server::trusting(proxies)` names the trusted proxies, each an address or a network (`10.0.0.0/8`), a flag or setting of the tool's own; a name that is neither is refused `bad_proxy`. A request from one has its client read from `X-Forwarded-For`, from the right, the first address no trusted proxy added; from any other address the header is ignored, and the client is the peer. `handle` takes it as `call.client`, for a quota or a fraud check.
- Health checks, never authenticated and in no API listing: `GET /healthz` answers 200 `{"live": true}` while the process serves; `GET /readyz` answers 200 `{"ready": true}` while the server is not draining and the probe `Server::ready_when(|| …)` answers `Ok`, such as while its store opens, else `not_ready` (503).
- Draining: sent SIGTERM, the server takes no new connection, answers `/readyz` `not_ready`, and `run` returns once every request it is answering is answered, or after its bound, `Server::drain_within(bound)`, 20 s unless it says, under the 30 s a container is given to stop; the binary then exits 0. A rolling release cuts no request.
- The request's id: its `X-Request-Id` when it is 1 to 128 printable ASCII bytes, else 32 hex digits made up. `handle` takes it as `call.request_id`, and the answer carries it in `X-Request-Id`.
- The log: every command's request is one JSON line on stderr, `{"request_id", "client", "method", "path", "status", "ms"}`; stdout keeps the one line `serve` prints as it starts.
