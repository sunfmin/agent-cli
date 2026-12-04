# An operator holds a credential of a role, every write is audited, and an irreversible command is planned first

iMealAgent's back office is a CLI, the client build of its server, run by its operators through an AI (the owner, 2026-12-04, Q18, Q24, Q25). The AI runs writes for a person, so each person needs a credential of their own, a role that limits what they may call, an audit of every write, and a plan to read before anything irreversible runs. Any agent-cli tool with a back office needs the same, so the runtime has a feature `operators`, beside a store and `serve`:

- **A credential** is `op_` and 32 random bytes, issued to one person with one role, revocable, expiring (30 days unless its issue says); the store keeps only its SHA-256, and every server sharing the store verifies it with one read. It travels in `X-Operator-Token`, apart from a session's `Authorization: Bearer`, so a tool may have both.
- **The roles** are a ladder, least first, `reader`, `support`, `admin` unless the tool gives its own: a role admits what the ones below it admit. Each command declares the least role it needs and whether it reads, writes or writes irreversibly, in one exhaustive `match` of the tool's `Request` (`Operated`), so a new command cannot be added without its needs.
- **The audit** is a table of the store with a trigger that refuses every update and delete (and truncate on Postgres): one row per call of a write, answered or refused, with who, role, AI session, command, request, the answer's first 1024 bytes and the plan.
- **A plan** is a row of the store: the operator, the command, the request's hash and the plan's hash, 5 minutes to confirm, used once. A confirm plans again and runs only if all four still hold, so a confirm runs what was read, and only once, on whichever server it reaches.

## Considered Options

- **A set of roles per command instead of a ladder**: more general, but each command would list every role that may call it, and a role added later would be added to each. A tool whose roles are not a ladder writes its own check in `handle`.
- **A stateless plan id, signed**: no table, but nothing stops a confirm from running twice within its time, and the signing key would be one more secret.
- **The plan's request only, not its answer**: a request confirmed after the world changed would run what nobody read; comparing the plan as JSON refuses it, `plan_changed`.
- **The audit written before the command, its answer after**: an append-only table cannot update its row; a row written after, and logged on stderr when it cannot be, keeps one row per call.

## Consequences

`agent-cli new --with operators` writes it (skeleton 12): the core's `Request` declares each command's needs, every command runs through `Operators::dispatch`, and the pattern's `purge` is planned before it runs; a tool with `session` too has a server that verifies either credential. A local run is `local:<login>` with the highest role, so the first admin is issued on the host that holds the store.
