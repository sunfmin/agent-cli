# Shared flags are agent-help's types, and a command takes at most nine options

Nothing bounded a command's flags, and nothing kept one flag name meaning one thing across tools. agent-cli's own `next --all` meant "every task, not only the first", usales's `dimension list --all` "deprecated ones too"; agent-cli's `--dry-run` and usales's each had help written by hand. An agent guesses a flag's meaning from its name, so the same name meaning two things makes it guess wrong.

TAOUP names the rules: "To do a new job, build afresh rather than complicate old programs by adding new features" (McIlroy, BSTJ 57(6), 1978, Foreword; ch. 1.6, http://www.catb.org/esr/writings/taoup/html/ch01s06.html), the Rule of Least Surprise (ch. 1.6), "don't provide configuration switches for what you can reliably detect automatically" and "ten options leads to 1024 times as much testing" (ch. 10.1), and the conventions that `-` names stdin and `--` ends the options (ch. 10.5).

So agent-help holds the table of shared flags, each a clap `Args` type a tool flattens in, its help written once there: `DryRun` (`--dry-run`), `Db` (`--db <PATH>`, global, whose help names the tool's `<NAME>_DB`, from `agent_help::env_name`, now that function's one home) and `All` (`--all`). There is no `--json`: every answer is JSON already. Each type's argument has an id no field of a tool's own takes, `agent_help::<flag>`, and `agent_help::check` refuses a command whose argument has a shared long name but not that id and help: one declared by hand. It also refuses a command with more than `MAX_OPTIONS` options of its own, naming the command and its count. A command's own options are its arguments that are neither positional, nor clap's `--help` and `--version`, nor global ones an ancestor declared; hidden ones count, since they too double the cases.

## The bound

Measured on the two tools built on agent-cli, counted as above:

- agent-cli: the most is `new`, 4 (`--dir`, `--with`, `--dry-run`, `--no-release`); `add`, `upgrade` and `next` take 2 or fewer.
- usales (`dsh-usales-cli` at 9c7ab65): the most is `dimension propose`, 9 (`--name`, `--column`, `--kind`, `--unit`, `--basis`, `--allowed`, `--weight`, `--reason`, `--company`); then `source add` and `source update`, 6, and `company add`, 5. Its global `--db` counts only on the tool itself.

The bound is 9, the largest command measured: every command there keeps working, and the next option past it is a new command. factorium is not built on agent-cli and was not measured.

## Considered Options

- **The bound from TAOUP's ten**: 10 lets the next option onto `dimension propose` without a second look; 9 holds the largest command where it is.
- **Recognise a hand-written flag by its help alone**: a copy of the help, word for word, would pass, a second home of one meaning; the id catches it unless copied on purpose.
- **Put `<NAME>_DB` in clap's `env` of `--db`**: a derived type's env is fixed when it is compiled, and the tool's name is not known there; the runtime's store reads the variable, and the help names it through `{const:DB_ENV}`, which every manual answers.

## Consequences

The skeleton's `--db` and `add --dry-run` are the shared types, at skeleton 8. A tool that declares `--dry-run`, `--db` or `--all` by hand, usales among them, fails its `check` when it moves to this agent-help, and takes the shared type then; its `--db` default and its `--all` text change to the shared meaning. The rule is a section of `help compose`.
