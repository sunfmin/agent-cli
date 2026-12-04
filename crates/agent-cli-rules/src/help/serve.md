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

## Listening

- `serve` listens on `127.0.0.1` by default, without auth: `Server::bind` refuses any other address (`not_loopback`).
- A tool serves another machine only with an authenticator, and only once its own decision record decides its auth: how a caller logs in, and how its credential is issued and kept. No tool serves another machine without one.

## Auth

- The tool's core defines its caller's identity, a type of its own (an enum such as `Anyone`, `Operator`, `User(id)`), and `handle` takes it beside the `Request`: `handle(&caller, request)`. Whether a caller may do a command is `handle`'s to answer, from it.
- Its effect crate implements `agent_cli_runtime::serve::Authenticator`: `authenticate` reads the request's `Headers` (`bearer()` is the token of `Authorization: Bearer <token>`) and answers the identity or a refusal, `no_credential`, `bad_credential` or `credential_expired` (401), or `forbidden` (403); the status derives from the refusal, as every refusal's does. `open` lists the paths of the commands any caller may call, such as a health check and the login itself: they are never authenticated, and `handle` takes `anyone()`.
- `Server::guarded(listen, authenticator)` listens on any address, `0.0.0.0` too, and `run_as` (`run_streams_as` with streams) answers each request with `handle` and the caller's identity; a refused caller is answered its refusal, and `handle` is not called.
- A command run in the process, with no HTTP, has no request to authenticate: the tool passes `handle` the identity its help names for a local run, such as the machine's operator.
- The client sends its credential with `serve::call_with(server, path, &request, &[("Authorization", "Bearer <token>")])`.
