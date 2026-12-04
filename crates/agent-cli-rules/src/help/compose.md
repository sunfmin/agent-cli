A command's answer may become another command's input: a command that takes one reads it as that answer's own type, versioned, and refuses what it does not know.

- It takes the answer as one JSON object, from a file argument, `-` for stdin, so `a | b -` composes them. Its type is the producing command's answer type itself, from that tool's pure crate: never a second schema of the same answer.
- An answer meant to be read by another program (on another machine, by another version) names its kind, `<tool>.<answer>`, and its format's version, beside its fields: `{"kind": "…", "version": <n>, …}`. The version is raised whenever a field is renamed, removed or changes meaning.
- The reader refuses an unknown kind, an unknown version and an unknown field, each with its code and fix, and never ignores one: the specification is generous, its reading strict. Its type derives `deny_unknown_fields`.
- A key that names a thing the next command takes as an argument is named as that argument: an answer's `id` feeds `--id`, not `entry_id`.
- `agent_cli_runtime::input` (the runtime's `input` feature) is the one reader: `input::read::<T>(path)` reads `T`, a type of the pure crate that implements `input::Format` (its `KIND` and `VERSION`), refusing with the runtime's codes `bad_input`, `unknown_kind`, `unknown_version` and `unknown_field`; the producer's `Answer` holds it as `input::Stamped<T>`, which prints its kind and version. The skeleton's `db` pattern composes `add` into `get -` so.
- A source that parses JSON from stdin other than through that reader is drift, `compose` ([alignment](help:alignment)). doctor reads its code, not its comments or string literals, and one file at a time: a read of stdin in one file passed to a parse in another goes unseen.

## Another machine

A tool reaches no other machine itself: how bytes get to another machine is its caller's choice, not the tool's.

- A tool reads and writes the machine it runs on. Another machine is reached by its caller, through a pipe, `<tool> … | ssh <host> <tool> … -`, or through the tool's own `serve` and its HTTP transport ([serve](help:serve)).
- A tool never runs a remote shell or copy program: `ssh`, `scp`, `sftp`, `rsync` or the like. A tool whose job is to call a service's API over HTTP is not caught by this rule.
- A source that runs one of them is drift, `remote_shell` ([alignment](help:alignment)), named by its file and line; its tests drive what they like.

## Flags

A flag's name means one thing in every tool, and a command does one job: an agent guesses what a flag does from its name, and each option doubles the cases to test.

- A new job is a new command, not a flag on an old one. A command takes at most {const:MAX_OPTIONS} options of its own, its positional arguments, the global options it inherits and its field flags aside; past it, split the command.
- A command that writes a record takes a flag per field, each under the help heading `agent_help::FIELDS` (`help_heading = agent_help::FIELDS`), made from the tool's one table of the record's fields: `provider add <name> --auth-url <URL> --port <PORT> …`. A field flag takes a value and sets that one field; it never chooses what the command does, so a switch, or a value that picks a mode (`--format`, `--mode`), is an option of its own wherever it is listed, and `check` counts every switch.
- What a tool can detect is no flag: it reads the terminal, the file or the store itself rather than ask.
- `-` names stdin where a file is taken; `--` ends the options, so an argument after it is never read as one.
- The shared flags mean the same everywhere, and a tool takes each from agent-help, flattened in with `#[command(flatten)]`, never declared by hand: `agent_help::DryRun`, `--dry-run`, which writes nothing and answers what the write would; `agent_help::Db`, `--db <PATH>`, global, the store, else `<NAME>_DB`, else the XDG data directory's; `agent_help::All`, `--all`, every one, not only those the command answers without it. There is no `--json`: every answer is JSON already.
- `agent_help::check` refuses a shared flag declared by hand and a command past the bound, naming the command and its count; a value-taking option under `agent_help::FIELDS` is not counted.
