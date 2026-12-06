A command is data: the parser turns it into a `Request`, one function `handle` answers it with an `Answer`, and the CLI only carries them.

- `Request` and `Answer` are types of a pure package, each read and written as JSON. The `Answer` is the JSON the command prints ([output](help:output)); a refusal is an `Answer` too.
- Every command runs through one function, `handle(Request) -> Answer`, in an effect library package: the package that reads the world, asks the pure packages, and acts.
- The binary is: parse, `Request`, a transport, `Answer`, print, exit code. The transport is in-process (a call to `handle`) or HTTP to a server's `handle` ([serve](help:serve)); nothing else differs.
- The HTTP API's bodies are `Request` and `Answer` themselves: there is no second schema of the API to keep in step.
- The exit code and the HTTP status are both derived from the refusal, in the pure package that holds the refusal codes, so a local run and a remote call answer the same: same JSON, same exit code.

## Their JSON

The skeleton's core package gives each the JSON shape below; a new command keeps it, and a template written by hand copies it.

- A `Request` is tagged: the command's name, in snake case, under `command`, and its fields beside it. `doctor` is `{"command": "doctor"}`; `add` is `{"command": "add", "text": "…", "id": null, "dry_run": false}`.
- A command with verbs holds a type of its own, tagged `verb`, its verb's name in snake case: both tags in one object, `{"command": "session", "verb": "refresh", "refresh": "<token>"}`. The tag is `verb` whatever the tool calls its verbs.
- A command with verbs and fields common to every verb keeps those fields once, beside its verbs, still one object: `{"command": "store", "verb": "push", "dry_run": false, "dir": null}`, never the verb an object of its own nested under a field's name.
- An `Answer` is untagged: each kind prints its fields alone, `{"findings": […]}` for `doctor`, with no tag naming it. JSON read back is the first kind whose fields fit it, so a kind whose JSON another would also read goes ahead of that other.
- A refusal is `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}` ([output](help:output)), each `code` a refusal's name in snake case, `"usage"`.

## Which machine it reads

- `handle` reads only the machine it runs on. Run locally, that is the caller's; served, the server's.
- A command that needs the caller's machine (its files, its CLIs, its environment) has the client read it and put what it read in the `Request`, as the effect package passes what it read to a pure package. `handle` then decides from the `Request`, wherever it runs.
- Each command's help says which side it reads: the caller's machine, through the `Request`, or the machine `handle` runs on.
