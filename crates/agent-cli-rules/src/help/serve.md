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

- `serve` listens on `127.0.0.1` by default, without auth.
- A listen address that is not loopback is refused until the tool's own decision record decides its auth: the refusal names that fix. No tool serves another machine without one.
