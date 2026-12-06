## In Rust

- A stream's reader never calls `read_to_end`, and its client is not `ureq`, which sends a whole body before it reads. The runtime's `stream::Events` is the event sink, `stream::here` runs a stream on stdin and stdout, `stream::call` carries it to a server, and `Server::run_streams` serves it.
