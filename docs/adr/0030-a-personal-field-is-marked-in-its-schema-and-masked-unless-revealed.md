# A personal field is marked in its schema and masked unless revealed

An operator's answers go into the context of the AI on their computer (the owner, 2026-12-04, Q26): for a user in China that is personal information leaving the country, for one abroad it is handed to the model's maker. So the runtime masks every personal field of an answer by default; the original is given only on an explicit reveal, to a role that may, and audited. A server in China admits only clients driven by models registered there.

- **The mark is the type's JSON Schema**, `#[schemars(extend("x-personal" = "<kind>"))]`: the `Answer` types already derive `JsonSchema` for `help openapi`, so the mark is written once, beside the field, and the document and the masking both read it. The server finds the fields by walking the schema of `A` beside the answer's JSON, every variant it could be.
- **The kinds** are `phone`, `email`, `name`, masked to stay recognisable to a person, and any other, free text among them, replaced whole. What each shows is decided in the pure crate, which Flux checks.
- **A reveal** is a header, `X-Reveal: true`, from a global `--reveal`: one flag for every command, not one per command. The role that may reveal is the tool's highest unless it says. Each reveal, allowed or refused, is a row of the operators' audit, a new column `revealed`; the audit itself keeps answers masked, since it is read through the same AI.
- **The models** a server admits are its configuration, `<NAME>_AI_MODELS`; the client declares its own, `X-AI-Model` from `<NAME>_AI_MODEL`. A declaration cannot be proven; it makes the rule the client's operator's to keep, and visible.

## Considered Options

- **A derive or attribute macro of our own**: one more proc-macro crate to keep in step with serde's renames; schemars already knows each field's JSON name and nests through every variant.
- **Masking in each tool's `handle`**: every tool writes it again, and one forgotten field leaks; the runtime masks at the one place every operator's answer passes.
- **Choosing the one variant an untagged answer is**: serde's choice is not in the schema; masking a field marked in any variant it could be masks more, never less.

## Consequences

A mark on a field that is not text makes the masked answer unreadable as its type: it is refused `unredactable` and nothing is sent. Requests are not masked: the audit keeps a request whole, and a request carries no secret ([operators](../../crates/agent-cli-rules/src/help/operators.md)). An answer's secret, such as an issued credential's token, is marked `x-secret` the same way: the caller is answered it whole, once, and the audit keeps it `[redacted]`, since anyone who reads the audit could otherwise act with it.
