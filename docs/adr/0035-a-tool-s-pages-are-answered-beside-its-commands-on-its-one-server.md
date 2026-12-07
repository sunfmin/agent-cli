# A tool's pages are answered beside its commands, on its one server

A tool that also serves pages to a browser (lightbox's review pages) had no way to answer a route of its own on the runtime's server, which answered only a command's `POST`, `/healthz` and `/readyz`. So it bound a front listener, peeked each connection's first request and relayed it to the runtime's server on a second port, or answered it with an HTTP/1.1 loop of its own: a second home for what the runtime's HTTP layer (ADR 0033) already does, and a kept-alive connection handed whole by its first request reached only the pages, never a command.

So `Server::pages(handle)` gives the runtime's server the tool's page handler, and the server answers with it each request that is not a command's `POST` to one of its paths, a health check or a stream: a page's `GET` or `HEAD`, a form's `POST`. It runs on the connection's own thread, as a command does, so a kept-alive connection may carry both in any order; it is authenticated by the tool's `Authenticator`, an open path matched without its query; it is logged, carries the request's id, and is counted while it is answered, so SIGTERM drains it as it drains a command.

`handle` takes the `Call`, as a command's handle does, and a `Page`: its method, target, path, query, headers and its body, unbounded, read as it comes. It answers a `Reply`, a status, headers and a body, which the runtime writes with its length and `X-Request-Id`, and of which a `HEAD` gets the head alone. Routing among the pages, and a page's bound on its body, are the tool's.

## Considered Options

- **The HTTP layer made public** (`connection`, `Request`, `Body`): each tool would write its own listener, accept loop, drain and log again, beside the runtime's.
- **A route table in the runtime** (method and path to a handler): the runtime would grow a router for what a `match` on `page.path()` answers in the tool.
- **A `Page` that writes its own answer to the socket**: a tool could stream a page, and could also forget to answer, or answer twice; a `Reply` value is answered once, by the runtime.

## Consequences

`Server` carries its authenticator's bound in its type (`Server<Au: Authenticator>`), since it holds a handler taking `Au::Identity`. A request the server routed to no command, and that no page handler was given for, is still `unknown_path`. A tool moving onto it drops its own listener and HTTP code; its pages and commands share one address.
