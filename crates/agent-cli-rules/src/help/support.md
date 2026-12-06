A tool with `support` answers its users: a user sends feedback from the app, with screenshots and diagnostics, which opens a ticket; the operators read, reply to and close tickets; a reply lands in the user's inbox, beside the tool's own system messages, and the tool pushes it to their devices.

The capability needs a store, `db` or `postgres`, `session`, whose users send feedback and own an inbox, and `operators`, who answer: `agent-cli new --with support` and `add support` bring them, with `serve`, and `db` when the tool has neither store. It is the runtime's feature `support`. This topic is the contract of every client of it, an app in another language among them: `<name> help openapi` derives the same paths, bodies and answers from the runtime's types.

## The command

The tool mounts the runtime's `support` command, `SupportCommand`, as `Support(SupportCommand)` in its clap tree; the binary reads it, with its files, into `Support(SupportRequest)` of its `Request` with `command.request(LIMITS)`, and `handle` answers it with `Support::answer(&who, request, mode)`. Its `Answer` holds `Support(support::Reply)` ahead of any variant that would read its JSON, with `From<support::Reply>`; its `Operated` match delegates to `SupportRequest::needs` and `confirm`.

`who` is `support::Who`, from the tool's caller: `Who::User(id)` for a user's session, `Who::Operator` for an operator's credential or a local run, `Who::Anyone` for an open command. A user is dispatched as an operator of the least role ([operators](help:operators)), so the role admits them, and `Support` refuses what is not theirs: `forbidden`.

## Paths, bodies and answers

Each verb is `POST /support/<verb>`. Its body is the tool's whole `Request`: the tool's own tag names `support`, and `SupportRequest`'s tag, `verb`, the subcommand, beside its flags. Under the skeleton's `#[serde(tag = "command")]`:

- `/support/feedback`, a user's: `multipart/form-data`, the part `request` `{"command": "support", "verb": "feedback", "text": "<text>", "screenshot": ["screenshot", …], "diagnostics": "diagnostics"}`, each file the name of its part, and a part `screenshot` for each screenshot, in order, and one part `diagnostics`, each with its `filename` and `Content-Type` ([serve](help:serve), "Files"); `screenshot` and `diagnostics` are left out when there are none. It answers `{"submitted": <ticket>, "attachments": <n>, "changed": true, "undo": null, "irreversible"}`.
- `/support/inbox`: `{"command": "support", "verb": "inbox"}`, a user's own, or `"user": "<id>"` beside it, an operator's to give. It answers `{"messages": [{"id", "kind", "ticket", "text", "at", "read"}], "unread": <n>}`, oldest first: `kind` is `reply`, support's reply to the ticket `ticket`, or `system`, the tool's own, `ticket` null; `read` whether its user marked it; `unread` how many are not.
- `/support/read`, a user's: `{"command": "support", "verb": "read", "message": <id>, "dry_run": false}`. It answers `{"read": <id>, "changed": true, "undo": null, "irreversible"}`, or `{"read": <id>, "changed": false}` when it was read before. A message not in the caller's inbox is refused `no_message` (404).
- `/support/tickets`, an operator's, the role `reader`: `{"command": "support", "verb": "tickets", "state": "open", "user": "<id>", "limit": 100}`, each filter left out for any. It answers `{"tickets": [{"id", "user", "state", "text", "attachments", "replies", "at"}]}`, newest first, `state` `open`, `answered` or `closed`.
- `/support/show`, an operator's, `reader`: `{"command": "support", "verb": "show", "ticket": <id>}`. It answers `{"ticket": {"id", "user", "state", "text", "at", "closed", "attachments": [{"id", "kind", "name", "content_type", "bytes"}], "replies": [{"message", "text", "at", "read"}]}}`, `kind` `screenshot` or `diagnostics`.
- `/support/attachment`, an operator's, `reader`: `{"command": "support", "verb": "attachment", "attachment": <id>}`. It answers `{"ticket", "attachment": {…}, "base64"}`, the file's bytes in base64.
- `/support/reply`, an operator's, `support`, irreversible: `{"command": "support", "verb": "reply", "ticket": <id>, "text": "<reply>"}`, and `"confirm": "<plan_id>"` to send it. Without it, it answers the plan, `{"plan": {"replied": <ticket>, "user", "text", "changed": true, "undo": null, "irreversible"}, "plan_id", "plan_expires", "confirm", "changed": false}`, and sends nothing; with it, the plan's answer ([operators](help:operators), "Irreversible commands").
- `/support/close`, an operator's, `support`: `{"command": "support", "verb": "close", "ticket": <id>, "dry_run": false}`. It answers `{"closed": <ticket>, "changed": true, "undo": null, "irreversible"}`, or `{"closed": <ticket>, "changed": false}` when it was closed.

Times are milliseconds since the epoch. A user sends with `Authorization: Bearer <access>` ([sessions](help:sessions)), an operator with `X-Operator-Token` ([operators](help:operators)). A ticket of no such id is refused `no_ticket`, an attachment `no_attachment` (404); an operator's inbox without `user`, `no_user` (400).

## Limits

- The text of feedback and of a reply is trimmed and at most 4000 characters: none is `empty_text`, more `text_too_long`. At most 5 screenshots, each `image/…`, and one diagnostics file of any type, each at most 8 MiB: `too_many_screenshots`, `not_an_image`, `too_large` (413).
- They are the runtime's `support::LIMITS`, a constant of the tool's core that may lower each, `LIMITS.lowered(text, screenshots, file)`, never raise it. The binary reads files with it, `Support::limited_to` holds the server to it, and the tool's `Api` takes it: `files_up_to(LIMITS.file)` and `repeating("screenshot", LIMITS.screenshots)`, so a server refuses a sixth part `screenshot` `bad_request` and bounds the body by every part.

## Tickets and the inbox

- A ticket is `open` until support replies, `answered` once it has, and `closed` once `close` closed it; a reply to a closed ticket still reaches its user and leaves it closed. Feedback is never withdrawn, and a ticket never opened again: the user's next feedback opens another.
- The inbox and its unread state are the backend's, so every device of the user reads the same. `Support::notify(user, text)` puts a message of the tool's own, `kind` `system`, such as a renewal's reminder, beside support's replies; it pushes nothing.
- Feedback is not a row of the audit, as a refresh is not: its request holds what the user gave and their files, which a row would keep whole. A mark read, a reply and a close are.

## Replies are pushed by the tool

The runtime has no push. The tool implements `support::Push`, `queue(&self, tx, reply: &Pushed) -> Result<(), Refusal>`, and gives it, `Support::pushing(push)`. A confirmed reply calls it once, inside the reply's transaction, before it commits: `tx` is the store's connection in that transaction, `Tx::Sqlite(&Connection)` or `Tx::Postgres(&mut Client)`, and the push queues with it in the tool's own table, so a push is queued if and only if its reply is. Its refusal rolls the reply back, and the reply answers it. A plan never calls it. The tool sends what it queued after the commit, its own job.

## Personal fields

What the user gave is personal ([operators](help:operators), "Personal fields"): a ticket's `text`, each attachment's `name` and an attachment's `base64` are `support::Given`, marked `text`, and an operator reads them `[redacted]` unless `--reveal` by a role that may. What support wrote, a reply's text and its plan, is never masked: the person reads a reply whole before confirming it.

## The store

The support tables are the runtime's, migrated after the tool's own steps, their version kept in `runtime_config`: `support_ticket`, `support_attachment`, the files' bytes beside their ticket, and `support_message`, the inbox.
