# Shared flags are agent-help's types, and a command takes at most nine options

Nothing bounded a command's flags or kept one flag name meaning one thing across tools: agent-cli's `next --all` meant "every task, not only the first", usales's `dimension list --all` "deprecated ones too". An agent guesses a flag's meaning from its name. TAOUP: "To do a new job, build afresh rather than complicate old programs" (ch. 1.6, http://www.catb.org/esr/writings/taoup/html/ch01s06.html), the Rule of Least Surprise (ch. 1.6), "don't provide configuration switches for what you can reliably detect automatically" and "ten options leads to 1024 times as much testing" (ch. 10.1).

So agent-help holds the shared flags, each a clap `Args` type a tool flattens in, its help written once: `DryRun`, `Db` (global, naming the tool's `<NAME>_DB`; `env_name` moves to agent-help) and `All`. No `--json`: every answer is JSON. Each type's argument has an id no field of a tool's own takes, `agent_help::<flag>`.

`check` refuses an argument with a shared long name but not that id and help, and a command with more than `MAX_OPTIONS` options of its own: neither positional, nor `--help` or `--version`, nor global from an ancestor; hidden ones count.

## The bound

- agent-cli: the most is `new`, 4 options.
- usales (`dsh-usales-cli` at 9c7ab65): `dimension propose`, 9; then `source add` and `source update`, 6.

The bound is 9, the largest command measured: every command keeps working, and the next option past it is a new command. factorium is not built on agent-cli.

- sesame, unmeasured then: `provider add` and `provider set`, 31, a flag per field of a provider, from its field table.

A field flag runs the same code whatever is set: its cases grow with the record, not twice per flag. So the bound counts behaviour: a value-taking (`Set`, `Append`) option under the help heading `agent_help::FIELDS` is not counted; a switch always is. The marker is on the argument: the field table stays its home.

## Considered Options

- **TAOUP's ten**: it lets the next option onto `dimension propose` unexamined.
- **Recognise a hand-written flag by its help alone**: a word-for-word copy, a second home, would pass.
- **`<NAME>_DB` as clap's `env` of `--db`**: a type's env is fixed at compile time, without the tool's name; the help names it through `{const:DB_ENV}`, which every manual answers.
- **A departure, like doctor's `[[departure]]`**: `check` reads no file, so it is a second home in code, and passes a bloated command too.
- **The record as JSON on stdin, or a command per field**: loses each field's help and error; 30 commands.

## Consequences

The skeleton takes the shared types, at skeleton 8. A tool that declares `--dry-run`, `--db` or `--all` by hand, usales among them, fails `check` on this agent-help and takes the shared type, its meaning with it. The rule is a section of `help compose`, with how a command takes a record's fields; a mode-picking option under `FIELDS` passes `check` unseen, and `help compose` names it an option.
