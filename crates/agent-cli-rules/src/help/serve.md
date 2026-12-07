## In Rust

- The builds are cargo features of the binary crate. A release ships the all-in-one build ([release](help:release)). A client build is `--no-default-features --features remote`, with no `rusqlite` and no `handle` crate in it.
- The body is the `Request` as serde writes it; a group's command is the runtime's `SessionCommand` or `JobCommand`. A caller of an open path is `anyone()`; `handle` decides from `call.identity`, and `call.path` is the path.
- No async runtime: the runtime serves each connection on a `std::thread` of its own, and `ureq` calls; no `tokio`.
- `help openapi`'s schemas are derived by `schemars`.

### A tool made by hand

- Its features, under `[features]` of the binary crate's `Cargo.toml`, the builds above: `default = ["local"]`, `local = ["dep:<name>-service"]`, `serve = ["local", "agent-cli-runtime/serve"]` and `remote = ["agent-cli-runtime/serve"]`. So that no build lacks a transport, its `lib.rs` says `#[cfg(not(any(feature = "local", feature = "remote")))] compile_error!("no transport: build with the feature `local` or `remote`");`.
- The `Request` and `Answer` of its pure crate derive serde's `Serialize` and `Deserialize`, and `schemars::JsonSchema` for `help openapi`. The `Answer` implements `agent_cli_runtime::Outcome`, its exit code and the HTTP status a server answers it with, and `From<agent_cli_runtime::Refusal>`, for a call refused before `handle` answers.
- The `Request` is a type of its own, never the clap enum: agent-help's shared flags (`agent_help::DryRun`, `All`, `DbUrl`) carry no serde. The binary takes each apart into a plain field, `Command::Add { text, dry_run: agent_help::DryRun { dry_run } } => Request::Add { text, dry_run }`. Read from `ArgMatches`, a flattened `DryRun`'s id is `agent_help::dry_run`.
- The API, one function: `Api::new(&Cli::command(), &["help", "serve"])`. Its second argument names the commands the binary answers itself, never served, each a path without its leading `/`.
- The client: `serve::call(server, &Api::path(&matches), &request)`, `matches` what clap parsed; it answers the `Answer` or the refusal. With no `--server`, the binary calls `handle` in the process.
- The server: `Server::bind(&listen)`, then `server.run(&api(), handle)`; with an authenticator, `Server::guarded` and `run_as`, as Auth says.
- `help api` answers `api().markdown()`, and `help openapi` `api().openapi::<Request, Answer>(own)`, `own` the entries of the tool's refusal table. A guarded tool's is `api().guarded(SCHEMES, OPEN).openapi::<Request, Answer>(own)`: `SCHEMES` the credentials its server takes, `Scheme::Operator(operator::needs_of::<Request>)` with operators and `Scheme::Bearer` with sessions, and `OPEN` the paths its authenticator opens, the same const its `guard` and `bearer` take.

### Pages

- The page handler: `server.pages(|call, page| …)` before `run_as` (or `run`, `run_streams_as`). `page` is a `serve::Page`: `method()`, `target()` (path and query), `path()`, `headers()` and `body()`, a `Read` the handler bounds itself. It answers a `serve::Reply`: `Reply::new(status, "text/html; charset=utf-8", body)`, and `.header("Location", "/")` for each header besides.

### Files

- A file parameter is a field of type `agent_cli_runtime::file::FileArg` in its clap command (`#[arg(long)] photo: FileArg`, the runtime's feature `files`). Its `Request` holds the `agent_cli_runtime::File` the binary reads from it, `photo.read(LIMIT)`. `serve::call` sends it as multipart.
- One given several times is a `Vec<FileArg>`, and its `Api` says how many it takes, `repeating("screenshot", 5)`. The `Api` takes the size limit, `files_up_to(LIMIT)`, and the bound of a body's files together, `files_together_up_to(BYTES)`.

### Listening and auth

- `Server::bind` refuses an address but loopback, `not_loopback`.
- The authenticator is `agent_cli_runtime::serve::Authenticator`: `authenticate` reads the request's `Headers` (`bearer()` is the token of `Authorization: Bearer <token>`), and `open` lists the open paths, for which `handle` takes `anyone()`.
- `Server::guarded(listen, authenticator)` listens on any address, and `run_as` (`run_streams_as` with streams) answers each request with `handle` and its `serve::Call`: `call.identity`, `call.client`, and `call.request_id`.
- `Sessions::bearer` is the users' authenticator ([sessions](help:sessions)), `Operators::guard` the operators' ([operators](help:operators)).
- The client sends its credential with `serve::call_with(server, path, &request, &[("Authorization", "Bearer <token>")])`.

### Behind a load balancer

- `Server::trusting(proxies)` names the trusted proxies; `handle` takes the client's address as `call.client`, and the request's id as `call.request_id`.
- The readiness probe is `Server::ready_when(|| …)`, ready while it answers `Ok`; the drain's bound is `Server::drain_within(bound)`, after which `run` returns.
