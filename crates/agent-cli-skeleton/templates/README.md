# {{name}}

`{{name}}` is a command-line tool whose first reader is an AI agent. Say here, in a sentence or two, what it does and for whom.

{{#release}}
## Install

```sh
brew install sunfmin/tap/{{name}}
```

{{/release}}
## Use

`{{name}} --help` is the manual, and its only copy: it lists every command, and `{{name}} <command> --help` says what one reads, writes and answers. Every command answers one JSON object on stdout; `{{name}} doctor` says whether this machine can run it.
{{#db|postgres|serve|jobs|stream}}

What it is built to do besides:

{{/db|postgres|serve|jobs|stream}}
{{#db|postgres}}
- It keeps what it records in a database of its own, and `{{name}} db export` writes it out.
- A command reads another's answer: `{{name}} add <text> | {{name}} get -`.
{{/db|postgres}}
{{#postgres}}
- Its store is Postgres, which many servers share: its tests and gate start throwaway clusters of the Postgres `tests/postgres.sh` names.
{{/postgres}}
{{#serve}}
- `{{name}} serve` serves its commands to clients; its client build, `--no-default-features --features remote`, keeps no store.
{{/serve}}
{{#jobs}}
- Long work runs as a job, resumed from its last checkpoint after a kill.
{{/jobs}}
{{#stream}}
- It reads a stream on stdin.
{{/stream}}

An agent that works with the tool is sent to its help by [the skill](skills/{{name}}/SKILL.md).

## Develop

`./gate.sh` is the definition of "may land": the same for a person and for factorium. How the tool is built is `agent-cli --help`.
