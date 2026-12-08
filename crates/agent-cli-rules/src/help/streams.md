## In Rust

- A stream's reader never calls `read_to_end`, and its client is not `ureq`, which sends a whole body before it reads. The runtime's `stream::Events` is the event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it.
- A stream command's `handle` takes `input: &mut dyn BufRead` and `events: &mut Events<'_>` beside its `Request`; `events.emit(&event)?` writes one `{"event": …}` line, flushed, and refuses `closed` once the reader is gone. It answers its `Answer`, which the runtime prints as the last line.
- Locally, `stream::here(&mut input, &mut output, |input, events| handle(request, input, events))` answers the exit code. To a server, `stream::call::<Request, Answer>(server, path, &request, input, &mut output)` does, or `stream::call_with` with headers, such as a credential.
- The server: `server.run_streams(&api, |request, input, events| …)`, or `run_streams_as` with the call first on a guarded one, answers every command, streams or not; the `Api` names which paths are streams, `.streams(&["/count", "/changes"])`.
