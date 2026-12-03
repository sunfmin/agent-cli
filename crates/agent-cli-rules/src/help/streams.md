A tool with `stream` has commands whose output is a stream: one JSON event per line, the last line its answer.

- Each command declares itself a stream or not; its help says which.
- A stream command's stdout is NDJSON: one `{"event": …}` per line, then its `Answer` as the last line. The exit code is derived from that last line, as any command's is from its answer ([output](help:output)).
- Its `handle` also takes a reader and an event sink. Locally the reader is stdin and the sink is stdout.
- Remotely, the client sends stdin as a chunked request body and the server answers a chunked body: both NDJSON, byte for byte what the CLI prints locally.
- `job follow` streams a job's events by reading them from the database ([jobs](help:jobs)).
- No SSE, no WebSocket. A browser client, once one exists, gets an SSE encoding derived from the same events.
