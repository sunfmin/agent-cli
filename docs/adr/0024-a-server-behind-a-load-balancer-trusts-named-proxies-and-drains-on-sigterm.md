# A server behind a load balancer trusts named proxies, answers health checks itself, and drains on SIGTERM

A tool's production backend runs as many `serve` processes behind a load balancer, each stateless, its data in Postgres (the owner, 2026-12-04: iMealAgent's backend runs on agent-cli's `serve`, scaled out). Behind one, a server needs four things the runtime gives every tool alike, so no tool writes them again:

- **The client's address**, for a quota or a fraud check. The peer is the load balancer, so the address is read from `X-Forwarded-For`, but only when the peer is one of the proxies the tool names (`Server::trusting`, addresses or networks); from any other peer the header is a client's word and is ignored. The header is read from the right: the first address no trusted proxy added is the client, since anything to its left was written by the client. The pure crate decides it (`client_ip`, `Network`), checked by Flux.
- **Health checks**, `GET /healthz` (alive) and `GET /readyz` (ready: not draining, and the tool's probe, such as its store opening, answers). They are the server's own, never authenticated, and not commands: a command is a `POST`, so no command path can collide with them, and they stay out of `help api` and `help openapi`, which a client is generated from.
- **Draining**: sent SIGTERM, the server closes its listener, answers `/readyz` `not_ready`, and returns once the requests it is answering are answered, or after a bound (20 s by default, under a container's 30 s to stop). A rolling release then cuts no request. The signal is read as a flag (`signal-hook`), and the accept loop polls it every 50 ms: no async runtime, no second thread blocked on the listener.
- **A request id**: the request's `X-Request-Id` when it is one printable token of at most 128 bytes, else 128 random bits in hex. It is in the answer's header and in the request's log line, one JSON line on stderr per command.

`handle` takes these beside the `Request` as one value, `serve::Call { identity, client, request_id }`, in place of the bare identity `run_as` took before: one argument that grows with what a request carries, rather than one more argument each time.

## Considered Options

- **The client's address read inside each tool's `Authenticator`**: no change to `handle`, but every tool would parse the header, and one that forgets the trust check believes any client.
- **The leftmost `X-Forwarded-For` address**: what a client most often means, and what it can forge: a quota keyed on it is no quota.
- **Health checks as tool commands, declared open**: each tool would write them again, and they would land in the generated client.
- **On SIGTERM, keep listening a while with `/readyz` failing, so the balancer sees it**: the balancer also deregisters a target as its connections are refused; one rule, refuse at once, is simpler to test and to reason about.

## Consequences

A guarded tool's `run_as` closure takes `&Call<Identity>`; `run` and `run_streams`, on loopback, are unchanged. The process of `serve` no longer dies at SIGTERM's default: it exits 0 once drained, and a request still running past the bound ends with the process.
