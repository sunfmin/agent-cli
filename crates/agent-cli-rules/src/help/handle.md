A command is data: clap parses it into a `Request`, one function `handle` answers it with an `Answer`, and the CLI only carries them.

- `Request` and `Answer` are serde types in a pure crate. The `Answer` is the JSON the command prints ([output](help:output)); a refusal is an `Answer` too.
- Every command runs through one function, `handle(Request) -> Answer`, in an effect library crate: the crate that reads the world, asks the pure crates, and acts.
- The binary is: parse, `Request`, a transport, `Answer`, print, exit code. The transport is in-process (a call to `handle`) or HTTP to a server's `handle` ([serve](help:serve)); nothing else differs.
- The HTTP API's bodies are `Request` and `Answer` themselves: there is no second schema of the API to keep in step.
- The exit code and the HTTP status are both derived from the refusal, in the pure crate that holds the refusal codes, so a local run and a remote call answer the same: same JSON, same exit code.

## Their JSON

The skeleton's core crate gives each the serde shape below; a new command keeps it, and a template written by hand copies it.

- `Request` is `#[serde(tag = "command", rename_all = "snake_case")]`: the variant's name, in snake case, under `command`, and its fields beside it. `doctor` is `{"command": "doctor"}`; `add` is `{"command": "add", "text": "…", "id": null, "dry_run": false}`.
- A command with verbs holds an enum of its own as one variant, `Session(SessionCommand)`, that enum tagged `#[serde(tag = "verb", rename_all = "snake_case")]`: both tags in one object, `{"command": "session", "verb": "refresh", "refresh": "<token>"}`. The tag is `verb` whatever the tool calls its verbs.
- A command with verbs and fields common to every verb keeps those fields once, beside its verb enum, the enum under `#[serde(flatten)]`: `Store { #[serde(flatten)] verb: StoreVerb, dir: Option<String> }`, `StoreVerb` tagged `verb` as above, is still one object, `{"command": "store", "verb": "push", "dry_run": false, "dir": null}`. Without `flatten` the verb is an object of its own, nested under its field's name. Flux checks a core crate with `flatten` in it as without: the template's `Purge` flattens its `Confirm` in.
- `Answer` is `#[serde(untagged)]`: each variant prints its fields alone, `{"findings": […]}` for `doctor`, with no tag naming it. JSON read back is the first variant whose fields fit it, so a variant whose JSON another would also read goes ahead of that other.
- A refusal is the variant `Refused`, `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}` ([output](help:output)), each `code` a `Refusal`, `#[serde(rename_all = "snake_case")]`: the variant's name in snake case, `"usage"`.

## Which machine it reads

- `handle` reads only the machine it runs on. Run locally, that is the caller's; served, the server's.
- A command that needs the caller's machine (its files, its CLIs, its environment) has the client read it and put what it read in the `Request`, as the effect crate passes what it read to a pure crate. `handle` then decides from the `Request`, wherever it runs.
- Each command's help says which side it reads: the caller's machine, through the `Request`, or the machine `handle` runs on.
