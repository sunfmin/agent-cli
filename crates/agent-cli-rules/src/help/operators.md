A tool with `operators` is run by its operators, the people of its back office and the AI they drive, through its client (`remote`, [serve](help:serve)): each holds a credential of their own with a role, each command declares the role it needs, every write is a row of an audit only ever appended to, and an irreversible command answers its plan before it runs.

The capability needs a store, `db` or `postgres`, and `serve`: `agent-cli new --with operators` and `add operators` bring `serve`, and `db` when the tool has neither store. It is the runtime's feature `operators`. Its credentials are an operator's, apart from the users' sessions ([sessions](help:sessions)): a tool may have both, and then its server's authenticator verifies either, an operator's credential first, a user dispatched as `user:<id>` with the least role.

## Credentials and roles

- `operator issue --operator <name> --role <role> [--days 30]` issues one person a credential, `op_` and 32 random bytes; the store keeps only its SHA-256. The answer shows the token once.
- The roles are `reader`, `support` and `admin` unless the tool gives its own, least first, with `Operators::with_roles`: each admits every command the roles before it admit. A role the list lacks is refused `unknown_role`.
- `operator revoke --operator <name>` ends every credential of a person, on every server sharing the store; `operator list` lists them, never a token. A revoked credential is refused `bad_credential`, an expired one `credential_expired`.
- The `operator` command needs the tool's highest role. The first admin is issued in the process, on the host that holds the store: a local run is `Operators::local()`, `local:<login>`, with the highest role.

## Each command's needs

- The tool's `Request` implements `operator::Operated`, one exhaustive `match` of its commands: `needs()` answers `Needs::read(role)`, `Needs::write(role)` or `Needs::irreversible(role)`, the least role that may call it; `confirm()` takes an irreversible command's `--confirm` out, `None` for any other. The runtime's `OperatorCommand` implements it; the tool's match delegates to it.
- Every command runs through `Operators::dispatch(&operator, path, request, |request, mode| handle(request, mode))`: a role below the one the command needs is refused `role_needed` (403), naming the role it needs, before `handle` runs.
- The server's authenticator is `Operators::guard(open)`: its identity is `Option<Operator>`, `{name, role, ai_session}`, from the request's `X-Operator-Token`; `None` for a caller of an open command, which the tool runs without `dispatch`. `call.path` is the command's path.

## The audit

- Every call of a write, and every call that asks to reveal its personal fields (below), answered or refused, is one row of `operator_audit`: `{at, who, role, ai_session, command, request, answer, plan, revealed}`, the request's JSON without its `--confirm`, the answer's first 1024 bytes with its personal fields masked, the plan it answered or ran, and whether the answer was given whole. A read that does not reveal is not audited.
- The table refuses every update and delete (a trigger on each store, truncate too on Postgres): it is only ever appended to. A row that cannot be written is logged instead, one JSON line on stderr.
- `operator audit [--operator <name>] [--limit 100]` answers it, newest first.
- A request carries no secret: its audit row keeps it whole. A file it carries ([serve](help:serve), "Files") is kept as `{part, name, content_type, bytes}`, `bytes` its length, never its bytes; the plan of an irreversible command hashes the request so too. An answer's secret, a credential its caller is answered once, is marked in its schema, `#[schemars(extend("x-secret" = true))]`, and its audit row keeps it `[redacted]`: `operator issue`'s `token` is so marked.

## Irreversible commands: plan, then confirm

- `handle` takes a `Mode` beside the request: `Mode::Plan` answers what the command would do, as its `--dry-run` does, and changes nothing; `Mode::Run` does it.
- Without `--confirm`, an irreversible command answers `{"plan": <its answer as a plan>, "plan_id": "plan_…", "plan_expires", "confirm": "--confirm <plan_id>", "changed": false}`. With `--confirm <plan-id>` beside the same arguments, the runtime plans it again and runs it only when the same operator, command, request and plan hold, within 5 minutes (`Operators::planning_for`), once. A plan id starts with `plan_`, as a credential starts with `op_`, so `--confirm` never reads it as a flag. Otherwise it is refused: `no_plan` (404), `plan_used`, `plan_expired` or `plan_changed` (409), and nothing runs.
- A plan is compared as JSON: what the world would see done, never a time or anything else that changes between two plans of the same world. A plan that changed is one the operator has not read.
- The command flattens `operator::Confirm` into its arguments and its `Request` (`#[command(flatten)] #[serde(flatten)] confirm: Confirm`).

## The client

- The client sends `operator::headers(name)` with every call (`serve::call_with`): `X-Operator-Token` from `<NAME>_OPERATOR_TOKEN`, else that field of the optokens profile named after the tool (`optokens get <name> --field <NAME>_OPERATOR_TOKEN`), and `X-AI-Session` from `<NAME>_AI_SESSION`, the id of the AI session that runs it, which its audit row keeps.
- A tool whose secrets are in its project's profile, named otherwise (one profile per repo, the tool a binary in it), sends `operator::headers_from(name, profile)` in place of `headers(name)`: the same headers, the credential read from `optokens get <profile> --field <NAME>_OPERATOR_TOKEN`. The variable keeps the tool's name.
- A client build takes the runtime's `operator-command` feature: the command, its answers and `headers`, with no store.

## Personal fields

An answer read by the AI that drives a client leaves the server: its personal information goes to the model's maker, and abroad. So every personal field is masked unless revealed.

- A tool marks each field of its `Answer` types that holds personal information in its JSON Schema, `#[schemars(extend("x-personal" = "<kind>"))]`, on the field or on a type of its own; `help openapi` shows the mark. The kinds: `phone` keeps its last 4 digits (`*******5678`), `email` the first character and the domain (`z***@example.com`), `name` its first character (`张**`); any other kind, `text` for free text among them, is replaced whole, `[redacted]`.
- `Operators::dispatch` masks the answer of every command, by the marks of its `Answer` type, in any variant it could be, and an irreversible command's plan too, before it leaves. A mark on a field that is not text makes the answer `unredactable` (500), and nothing of it is sent.
- `--reveal` (`operator::Reveal`, flattened into the tool's global arguments) sends `X-Reveal: true`: the fields come whole to a role that may reveal them, the tool's highest unless `Operators::revealing_to(role)` says, and the call is a row of the audit, `revealed` true. A role below it is refused `reveal_forbidden` (403), and that call is a row too.

## The models that may drive a client

- A server whose operators may only reach some models (one in China admits only the models registered there) lists them in `<NAME>_AI_MODELS`, comma-separated, or `Operators::admitting_models`. A client then declares its model, `X-AI-Model` from `<NAME>_AI_MODEL`, which `operator::headers` sends; one not listed, or none declared, is refused `model_not_allowed` (403) before any command runs. With no list, any model is admitted.
