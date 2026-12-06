# The runtime serves each connection on a thread of its own, with an HTTP/1.1 of its own

`tiny_http` 0.12.0, its last release, ran each connection as one task of a pool for the connection's whole kept-alive life, and the pool starved: a burst of connections all saw the same idle workers before any woke, so with 4 idle and 6 new, 2 sat queued, unanswered, until a kept-alive one closed: of 16 kept-alive connections opened at once, one was unanswered within 3 s in 4 runs of 4. The pool is private, its fix an unmerged upstream PR (tiny-http/tiny-http#291).

So the runtime's server (`crates/agent-cli-runtime/src/serve/http.rs`) accepts on its own `TcpListener` and reads each connection on a `std::thread` of its own, its requests one after another: a request line and headers within 64 KiB, a body framed by `Content-Length` or chunks (`chunked_transfer`, as the stream's client reads), never both, `Expect: 100-continue` answered at once.

A body not read to its end is read to it after the answer, and the connection ends; a stream's answer is its head with `Transfer-Encoding: chunked`, the body's reader and the socket's writer handed over together, and the connection ends after it. Sent SIGTERM, the server wakes its own `accept` with a connection to itself, closes the listener, and each connection waiting for its next request ends within the poll.

## Considered Options

- **tiny_http vendored with the pool fixed**: some 3,400 lines of a crate no one here wrote, under the gate's coverage and its growth, to change one line of it.
- **A git fork of tiny_http carrying #291**: a repo outside this one to keep, still on a crate with no releases.
- **An async server**: the rules name threads and no `tokio`.

## Consequences

A connection costs a thread while it is open, kept-alive or not, as it did under tiny_http's pool. A stream's answer no longer carries an upgrade's `Connection: upgrade` and `Upgrade: ndjson`. The parser is the runtime's to keep: it refuses what it does not read (a version not HTTP/1.x, a header without `:`, a transfer coding other than `chunked`, a body framed both ways) with 400 and ends the connection.
