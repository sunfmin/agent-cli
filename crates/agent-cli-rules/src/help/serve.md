A tool with `serve` builds as one, two or three binaries of one name: local, server and client, chosen by cargo features of its one binary crate.

## Builds

- `local`, the default: `handle` and the database in the process.
- `serve`: adds `<name> serve`; needs `local`, since it serves the `handle` in the process.
- `remote`: an HTTP client to a server's `handle`, chosen by `--server <url>` or the environment variable `<NAME>_SERVER`.
- The builds: all-in-one, `local,serve,remote`; a server, `serve`; a client, `--no-default-features --features remote`, which has no `rusqlite` and no `handle` crate in it.
- Each build's binary has the tool's one name. A release ships the all-in-one build ([release](help:release)).

## HTTP

- HTTP/1.1 and JSON. Each command has one path, derived from clap's command tree: `POST /<command>/<subcommand>`. The request body is the `Request`, the response body the `Answer`, and the status is derived from the refusal as the exit code is ([handle](help:handle)).
- `tiny_http` serves and `ureq` calls: no async runtime, no `tokio`. A request is served by `std::thread`.
- `<name> help api`, made from the same help, lists every path with its command's line. `<name> help openapi` answers the same paths as an OpenAPI 3.1 document, for a client generator: its schemas are derived by `schemars` from the `Request` and `Answer` types of the tool's pure crate, each operation takes the `Request` and answers the `Answer`, and a status from 400 up answers the refused shape, its fault codes the runtime's and the tool's. Both are derived, from the clap tree and the types, each time they are asked for: the OpenAPI document is not a second home of the API, and nothing keeps it by hand.

## Files

- A command that takes a file, such as a photo, has a file parameter: a field of type `agent_cli_runtime::file::FileArg` in its clap command (`#[arg(long)] photo: FileArg`, the runtime's feature `files`, which `serve` brings). Its `Request` holds the `agent_cli_runtime::File` the binary reads from it, `photo.read(LIMIT)`: the bytes, the file's name and its content type, which `handle` takes the same however the command came.
- Locally it is a path, `--photo <path>`. Over HTTP the body is `multipart/form-data`: the part `request` is the `Request` as JSON, in which the file is the name of its part, and the part `photo`, named as the parameter is, holds the file, its `filename` and `Content-Type` the file's. `serve::call` sends it so; `help openapi` describes the command so.
- The tool declares how large a file may be once, a constant of its core: the binary reads with it, and its `Api` takes it, `files_up_to(LIMIT)`, 1 MiB unless it says. A larger file is refused `too_large` (413): locally before it is read, served as soon as the server has read past the limit, or before a byte when the body's length says so. The `Request`'s JSON is at most 1 MiB.
- A stream or a job takes no file: a stream's input is its upload, and a job's request is kept in its store.

## Listening

- `serve` listens on `127.0.0.1` by default, without auth: `Server::bind` refuses any other address (`not_loopback`).
- A tool serves another machine only with an authenticator, and only once its own decision record decides its auth: how a caller logs in, and how its credential is issued and kept. No tool serves another machine without one.

## Auth

- The tool's core defines its caller's identity, a type of its own (an enum such as `Anyone`, `Operator`, `User(id)`), and `handle` takes it beside the `Request`: `handle(&caller, request)`. Whether a caller may do a command is `handle`'s to answer, from it.
- Its effect crate implements `agent_cli_runtime::serve::Authenticator`: `authenticate` reads the request's `Headers` (`bearer()` is the token of `Authorization: Bearer <token>`) and answers the identity or a refusal, `no_credential`, `bad_credential` or `credential_expired` (401), or `forbidden` (403); the status derives from the refusal, as every refusal's does. `open` lists the paths of the commands any caller may call, such as a health check and the login itself: they are never authenticated, and `handle` takes `anyone()`.
- `Server::guarded(listen, authenticator)` listens on any address, `0.0.0.0` too, and `run_as` (`run_streams_as` with streams) answers each request with `handle` and the caller's identity; a refused caller is answered its refusal, and `handle` is not called.
- A command run in the process, with no HTTP, has no request to authenticate: the tool passes `handle` the identity its help names for a local run, such as the machine's operator.
- The client sends its credential with `serve::call_with(server, path, &request, &[("Authorization", "Bearer <token>")])`.
