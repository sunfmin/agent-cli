# agent-help

The help of a command-line tool whose reader is an AI agent: written where each fact lives, assembled into one Markdown manual.

## Language

**Manual**:
Everything a tool's help says, in Markdown as written: its commands, its topics, its tables. `<binary> help all` answers it whole.
_Avoid_: docs, man page

**Index**:
What `<binary> --help` answers: the tool's own text, then each command's line (the first line of its text) under its group, then each topic's line (the first sentence of its Markdown).
_Avoid_: summary, table of contents

**Help**:
A fact's Markdown, as its author wrote it, for an agent to read.
_Avoid_: docs, description, explanation

**Topic**:
A piece of the manual that belongs to no single command, shown by `<binary> help <name>`.
_Avoid_: guide, page, article

**Topic reference**:
The command that shows a topic, which a tool's own messages carry instead of writing the topic's name out.
_Avoid_: link, pointer

**Topic link**:
`[...](help:<topic>)` written inside a help, sending the reader to a topic by its name.
_Avoid_: reference, pointer

**Table**:
A closed set of facts of one kind, such as a tool's refusal codes, whose every entry carries its help.
_Avoid_: registry, catalog

**Entry**:
One member of a table: its name, as a tool prints it, and its help.
_Avoid_: item, row

**Group**:
Who runs a command, such as "Run by the operator": the manual lists commands under it. A subcommand declares it where it is defined.
_Avoid_: category, section

**Placeholder**:
`{table:<name>}` or `{const:<NAME>}` written inside a help, standing for a table or a value the tool registered, so a fact is written once.
_Avoid_: variable, macro, template

**Fault**:
One thing wrong with a manual, or with what it was asked, as a sentence that says how to fix it. An answer that finds any names every one at once.
_Avoid_: error, problem, issue

**Rule**:
How every CLI is built here, one part of it per topic of `agent-cli`'s manual, its one hand-written home.
_Avoid_: guideline, convention

**Skill**:
`skills/agent-cli/SKILL.md`: a front matter, then `agent-cli help all`, generated and never edited by hand.
_Avoid_: guide, doc

**Pure crate**:
A crate that decides and does no I/O; Flux checks every function of it.
_Avoid_: core, lib

**Effect crate**:
The one crate that reads the world, asks the pure crates, and acts: a library holding `handle`, which the binary calls in-process or a server serves.
_Avoid_: shell, runtime

**Handle**:
`handle(Request) -> Answer`, the one function every command of a tool runs through; the binary only parses, carries and prints.
_Avoid_: dispatcher, controller

**Request**:
A command as data: what clap parsed, as a serde type in a pure crate, and the body of its HTTP call.
_Avoid_: payload, params

**Answer**:
What a command answers, the JSON object it prints and the body of its HTTP response; its exit code and HTTP status are derived from it.
_Avoid_: response, result

**Capability**:
One of `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators`, `support`: what a tool chooses beyond the core, recorded in the tool's agent-cli.toml.
_Avoid_: plugin, module, extension

**Job**:
A command run as a row of the tool's database by a process of its own, in checkpointed steps, under a lease.
_Avoid_: task, background process

**Runner**:
The process that runs a job, `<name> job run <id>`, spawned detached; as it ends it takes the next queued job.
_Avoid_: worker, daemon

**Stream**:
A command whose stdout is one event per line, then its answer as the last line; its `handle` also takes a reader and an event sink.
_Avoid_: pipe, feed

**File parameter**:
A command's parameter that takes a file: a path locally, `--photo <path>`, and served a part of a `multipart/form-data` body named as the parameter is; `handle` takes the same `File` either way, at most the tool's declared limit.
_Avoid_: upload, attachment

**Session**:
A user's access token and refresh token, issued by the tool's login: the access token signed and short, verified by any server sharing the store; the refresh token traded once for the next pair, its whole chain ended when one is used twice.
_Avoid_: login (the command that issues one), token (one of its two)

**Operator**:
A person of a tool's back office, or the AI they drive, holding a credential of their own with one of the tool's roles; every write they call is a row of the audit, which is only ever appended to.
_Avoid_: staff, admin (one of its roles), user (the tool's end users, whose sessions are apart)

**Plan**:
What an irreversible command answers without `--confirm`: what it would do, and an id that `--confirm` runs once, for the same operator, command and request, while what it would do is the same, within its time.
_Avoid_: preview, dry run (a write's own flag)

**Personal field**:
A field of an answer that holds personal information, marked so in its type's JSON Schema (`x-personal`, its kind): a server masks it before the answer leaves, unless an operator whose role may reveal it asks, and that call is a row of the audit.
_Avoid_: PII, sensitive field, secret (a credential, which no answer carries)

**Ticket**:
A user's feedback to support, with its screenshots and diagnostics: open, answered once support replied, closed once support closed it; never withdrawn.
_Avoid_: issue, case, request (a command as data)

**Inbox**:
A user's messages from the backend, support's replies and the tool's own system messages, with whether each is read: kept by the backend, so every device reads the same.
_Avoid_: notifications, messages (its items)

**Push**:
The tool's own delivery of a reply to a user's devices, which the runtime has none of: queued by the tool's `support::Push` inside the reply's transaction.
_Avoid_: notification, callback

**Event**:
One line of a stream before its answer, `{"event": …}`; a job's events are rows of its database.
_Avoid_: message, progress

**Lost**:
A job whose runner stopped beating its lease before it ended; `job resume` goes on from its last checkpoint.
_Avoid_: stale, orphaned, dead

**Drift**:
Where a tool's repository departs from the current rules without declaring it in the tool's agent-cli.toml.
_Avoid_: lint, violation

**Departure**:
A rule a tool keeps otherwise, declared in its agent-cli.toml as a `[[departure]]` with the decision record that decides it: no drift.
_Avoid_: exception, waiver, exemption

**Header**:
The comment line heading each file of the skeleton, `generated by agent-cli, do not edit: skeleton <version>, <hash>`: while the rest of the file has that hash it is the skeleton's, which `agent-cli upgrade` rewrites; without it, the tool's own.
_Avoid_: banner, marker

**Output contract**:
Every command prints exactly one JSON object on stdout; a failure is `{"error": "…"}` and a non-zero exit.
_Avoid_: output format, protocol

**Format**:
What an answer another program reads says it is: its kind, `<tool>.<answer>`, and its version, printed beside its fields; the reader refuses any other.
_Avoid_: schema, envelope

**Skeleton**:
The files `agent-cli new` writes for a new tool: its workspace, gate and agent-cli.toml, each from an embedded template, versioned as a whole.
_Avoid_: scaffold, boilerplate, template (a template is one file of it)

**Seed**:
A file `agent-cli new` writes once, unheaded, the tool's own from the start, which `upgrade` never writes, only answers as a finding with a diff where the skeleton changed it since the tool's skeleton: `agent-cli.toml`, `.gitignore`, `factorium.toml`, `slimfit.toml`, `truefit.toml`, the CI workflow; a tool written `--in-repo` has the repository root's `factorium.toml`, `slimfit.toml` and CI in place of its own.
_Avoid_: default, initial file

**Section**:
A part of a template kept or dropped whole by the capabilities a tool chose, between a line ending in `{{#db}}` (or `{{^db}}`, kept when it is not chosen) and one ending in `{{/db}}`.
_Avoid_: block, conditional, if

**Pattern**:
A capability's code in the skeleton that is not the tool's own, such as `db`'s table `entry`: wired as the tool's own would be, and replaced by it.
_Avoid_: sample, example, demo

**Sample**:
The skeleton as `agent-cli new demo` writes it, whose own gate this repo's gate runs: the bare sample, with no capability, the full sample on each store, `--with db,serve,jobs,stream,support` and `--with postgres,serve,jobs,stream,session,operators,support`, and the in-repo sample, `--in-repo --with db,serve` in a scratch repository's `server/`.
_Avoid_: example, fixture
