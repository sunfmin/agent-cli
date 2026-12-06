# A stream's two bodies flow at once: its client is the runtime's own socket, its server takes the connection whole

A stream command reads stdin and emits events while it reads, so over HTTP the request's body and the response's flow at the same time. `ureq` sends a whole body before it reads the answer: a stream that emits more than the sockets buffer while stdin still comes would block both ends.

So `agent_cli_runtime::stream::call` writes the request on a `TcpStream` of its own, stdin in chunks from one thread while the other prints the chunks the server answers. `Server::run_streams` reads the request's first line, the `Request`, then answers its head, `Transfer-Encoding: chunked`, which hands it the body's reader and the socket's writer together, and writes the chunks itself (ADR 0033). Every other command keeps `ureq` and the server's own answer.

## Considered Options

- **The request's body read whole, then the answer**: memory grows with stdin; the rule is a stream in bounded memory.
- **The events spooled to a file until the body is read**: bounded memory, but no event reaches the caller before stdin ends.
- **A body ended by closing the connection**: the server keeps a connection open for the next request unless the client said `close`; a chunked body ends itself.
- **An async server**: the rules name threads.

## Consequences

A stream's HTTP status is 200 once it starts; its answer, the last line, carries the exit code, as locally. The client sends `Connection: close`.
