A tool with `stream` has commands whose output is a stream: one JSON event per line, the last line its answer.

- Each command declares itself a stream or not; its help says which.
- A stream command's stdout is NDJSON: one `{"event": …}` per line, then its `Answer` as the last line. The exit code is derived from that last line, as any command's is from its answer ([output](help:output)).
- Its `handle` also takes a reader and an event sink. Locally the reader is stdin and the sink is stdout. The reader is fed a chunk at a time, never read to its end at once, so a stdin of any length streams through in bounded memory.
- An event that cannot be written, its reader gone (`| head -1`, a client that left), refuses `closed`: the command stops there and the process ends quietly, nothing on stderr.
- Remotely, the client sends a chunked request body, the `Request` as its first line and then stdin as it is read, and the server answers a chunked body, status 200, each line as it is emitted: both NDJSON, the answer byte for byte what the CLI prints locally. Both bodies flow at once, so the client is the runtime's own socket, not an HTTP client that sends a whole body before it reads. Once the command has answered, the server shuts its side and reads the rest of stdin, dropped, until the client ends it or closes, a few seconds at most, then closes: closing with stdin unread would reset the connection, and the client would lose the end of the answer. The client closes as soon as it has the answer, so a stdin that never ends (a terminal's) does not keep the stream open.
- `<name> help api` marks each stream's path.
- `job follow` streams a job's events by reading them from the database ([jobs](help:jobs)): the runner keeps each event its command emits as a row.
- `changes --follow` streams the store's changes as their writes commit, read from the database the same way ([database](help:database)): every tool with a store has it, whether or not it chose `stream`.
- No SSE, no WebSocket. A browser client, once one exists, gets an SSE encoding derived from the same events, `changes --follow`'s among them.
