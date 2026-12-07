A tool with `serve` builds as one, two or three binaries of one name: local, server and client, chosen by build options of its one binary package.

## Builds

- `local`, the default: `handle` and the database in the process.
- `serve`: adds `<name> serve`; needs `local`, since it serves the `handle` in the process.
- `remote`: an HTTP client to a server's `handle`, chosen by `--server <url>` or the environment variable `<NAME>_SERVER`.
- The builds: all-in-one, `local,serve,remote`; a server, `serve`; a client, `remote` alone, which has no database driver and no `handle` package in it.
- Each build's binary has the tool's one name. A release ships the all-in-one build ([release](help:release)).

## HTTP

- HTTP/1.1 and JSON. Each command has one path, derived from the command tree: `POST /<command>/<subcommand>`. The request body is the `Request`, the response body the `Answer`, and the status is derived from the refusal as the exit code is ([handle](help:handle)).
- The body is the tool's whole `Request` as JSON, not the subcommand's arguments alone. The skeleton's `Request` is tagged `"command"` and a group's command (`session`, `job`) `"verb"`, both snake_case, each argument a field of its own name, as the session commands' bodies show ([sessions](help:sessions)). A `--dry-run` left out is false. A client in another language writes that JSON; `help openapi` gives each body's schema.
- The path routes and authenticates; the body alone says which command `handle` runs, and nothing checks one against the other. An unknown path is refused `unknown_path` (404), a body that is not a `Request` `bad_request` (400). A caller of an open path is anyone whatever its body names, so `handle` decides from the caller's identity, never from the path it was sent to; the call carries the path.
- No async runtime: a request is served by a thread of its own.
- `<name> help api`, made from the same help, lists every path with its command's line. `<name> help openapi` answers the same paths as an OpenAPI 3.1 document, for a client generator: its schemas are derived from the `Request` and `Answer` types of the tool's pure package, each operation takes its command's part of the `Request` (the variant its path names by its tags, `command` and `verb`, as a schema of its own; the whole `Request` where none is found) and answers the `Answer`, and a status from 400 up answers the refused shape, its fault codes the runtime's and the tool's. A guarded server's document declares each credential it takes, among its `securitySchemes`, `operator` (the header `X-Operator-Token`) and `bearer` (`Authorization: Bearer`); gives every operation but an open path's `security`, any one of them; and, with operators, names in each operation's `description` and `x-role` the least role its command needs. Both are derived, from the command tree and the types, each time they are asked for: the OpenAPI document is not a second home of the API, and nothing keeps it by hand.

## Pages

A tool that also serves pages to a browser serves them on the same server and address as its commands, with no listener or HTTP code of its own: it gives the server a page handler, which answers every request that is not a command's `POST`, a health check or a stream, a page's `GET` or `HEAD`, a form's `POST`.

- The handler takes the call, as `handle` does, and the request: its method, target (its path and query), path, headers and body. It answers a status, headers and a body; the server adds the body's length and `X-Request-Id`, and answers a `HEAD` the head alone.
- A page is authenticated as a command is, an open path matched without its query, and a refused caller is answered the refusal as JSON. It is logged, and drained on SIGTERM, as a command is.
- One kept-alive connection carries pages and commands in any order. Which pages there are, and how much of a body a page reads, are the tool's; a request no page answers is answered as the tool says, such as 404.
- Pages are no part of the API: `help api` and `help openapi` list the commands alone.

## A tool made by hand

A tool `agent-cli new` did not make (`agent-cli add serve` answers `no_skeleton`) wires `serve` into its binary package by hand, as the skeleton's binary does: the builds above, none of them without a transport; a `Request` and `Answer` read and written as JSON, with their schema for `help openapi`, the `Answer` deciding its exit code and HTTP status and answering a call refused before `handle`; the `Request` a type of its own, never the parser's; the API, made from the command tree, naming the commands the binary answers itself, never served (`help`, `serve`, with jobs `job/run`, or a command of the tool's own such as `db/import`); the client, which calls `handle` in the process when there is no `--server`; the server; and `help api` and `help openapi` answered from the API.

## Files

- A command that takes a file, such as a photo, has a file parameter, the runtime's, which `serve` brings. Its `Request` holds the file the binary reads from it: the bytes, the file's name and its content type, which `handle` takes the same however the command came.
- Locally it is a path, `--photo <path>`. Over HTTP the body is `multipart/form-data`: the part `request` is the `Request` as JSON, in which the file is the name of its part, and the part `photo`, named as the parameter is, holds the file, its `filename` and `Content-Type` the file's. The runtime's client sends it so; `help openapi` describes the command so.
- A file parameter given several times, `--screenshot a.png --screenshot b.png`, is a list: a part of its name for each file, in order. The tool's API says how many it takes; a server refuses one more `bad_request`, and `help openapi` describes the part as an array. Each time it may be given adds a whole file's limit to the body's bound: 1000 times with files of 256 MiB lets a body be 1000 × 256 MiB.
- A server bounds a body: 1 MiB for the `Request`'s JSON, and for its files the least of each part's limit summed, a part once for each time it may be given, and the tool's bound of them together, none unless its API says. A body whose files pass that bound is refused `too_large` (413), as soon as the server has read past it, or before a byte when the body's length says so; `help openapi` gives the bound in the body's description. Locally each file is read alone, against its own limit.
- The tool declares how large a file may be once, a constant of its core: the binary reads with it, and its API takes it, 1 MiB unless it says. A larger file is refused `too_large` (413): locally before it is read, served as soon as the server has read past the limit, or before a byte when the body's length says so. The `Request`'s JSON is at most 1 MiB.
- A stream or a job takes no file: a stream's input is its upload, and a job's request is kept in its store.

## Listening

- `serve` listens on `127.0.0.1` by default, without auth: it refuses any other address (`not_loopback`).
- A tool serves another machine only with an authenticator, and only once its own decision record decides its auth: how a caller logs in, and how its credential is issued and kept. No tool serves another machine without one.

## Auth

- The tool's core defines its caller's identity, a type of its own (such as `Anyone`, `Operator`, `User(id)`), and `handle` takes it beside the `Request`: `handle(&caller, request)`. Whether a caller may do a command is `handle`'s to answer, from it.
- Its effect package implements the runtime's authenticator: it reads the request's headers (the bearer token of `Authorization: Bearer <token>`) and answers the identity or a refusal, `no_credential`, `bad_credential` or `credential_expired` (401), or `forbidden` (403); the status derives from the refusal, as every refusal's does. It lists the paths of the commands any caller may call, such as a health check and the login itself: they are never authenticated, and `handle` takes anyone.
- A guarded server listens on any address, `0.0.0.0` too, and answers each request with `handle` and its call: the caller's identity, the client's address, and the request's id; a refused caller is answered its refusal, and `handle` is not called.
- A command run in the process, with no HTTP, has no request to authenticate: the tool passes `handle` the identity its help names for a local run, such as the machine's operator.
- A tool whose users log in takes `session`: its login issues sessions, and the runtime's bearer authenticator is its authenticator, ready made ([sessions](help:sessions)).
- A tool run by a back office takes `operators`: each operator's credential and role, the runtime's guard its authenticator, ready made, an audit of every write, and a plan before every irreversible command ([operators](help:operators)).
- The client sends its credential as a header beside its call: `Authorization: Bearer <token>`.

## Behind a load balancer

A tool scaled out runs as many `serve` processes behind a load balancer, each stateless, its data in the Postgres store ([database](help:database)).

- HTTPS ends at the load balancer: `serve` speaks plain HTTP and has no TLS. It listens where only the load balancer reaches it.
- The client's address: the server names the trusted proxies, each an address or a network (`10.0.0.0/8`), a flag or setting of the tool's own; a name that is neither is refused `bad_proxy`. A request from one has its client read from `X-Forwarded-For`, from the right, the first address no trusted proxy added; from any other address the header is ignored, and the client is the peer. `handle` takes it in its call, for a quota or a fraud check.
- Health checks, never authenticated and in no API listing: `GET /healthz` answers 200 `{"live": true}` while the process serves; `GET /readyz` answers 200 `{"ready": true}` while the server is not draining and the tool's readiness probe answers that it is ready, such as while its store opens, else `not_ready` (503).
- Draining: sent SIGTERM, the server takes no new connection, answers `/readyz` `not_ready`, and returns once every request it is answering is answered, or after its bound, 20 s unless the tool says, under the 30 s a container is given to stop; the binary then exits 0. A rolling release cuts no request.
- The request's id: its `X-Request-Id` when it is 1 to 128 printable ASCII bytes, else 32 hex digits made up. `handle` takes it in its call, and the answer carries it in `X-Request-Id`.
- The log: every command's request is one JSON line on stderr, `{"request_id", "client", "method", "path", "status", "ms"}`; stdout keeps the one line `serve` prints as it starts.
