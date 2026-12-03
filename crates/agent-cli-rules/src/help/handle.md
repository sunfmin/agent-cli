A command is data: clap parses it into a `Request`, one function `handle` answers it with an `Answer`, and the CLI only carries them.

- `Request` and `Answer` are serde types in a pure crate. The `Answer` is the JSON the command prints ([output](help:output)); a refusal is an `Answer` too.
- Every command runs through one function, `handle(Request) -> Answer`, in an effect library crate: the crate that reads the world, asks the pure crates, and acts.
- The binary is: parse, `Request`, a transport, `Answer`, print, exit code. The transport is in-process (a call to `handle`) or HTTP to a server's `handle` ([serve](help:serve)); nothing else differs.
- The HTTP API's bodies are `Request` and `Answer` themselves: there is no second schema of the API to keep in step.
- The exit code and the HTTP status are both derived from the refusal, in the pure crate that holds the refusal codes, so a local run and a remote call answer the same: same JSON, same exit code.

## Which machine it reads

- `handle` reads only the machine it runs on. Run locally, that is the caller's; served, the server's.
- A command that needs the caller's machine (its files, its CLIs, its environment) has the client read it and put what it read in the `Request`, as the effect crate passes what it read to a pure crate. `handle` then decides from the `Request`, wherever it runs.
- Each command's help says which side it reads: the caller's machine, through the `Request`, or the machine `handle` runs on.
