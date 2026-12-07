A tool with `support` answers its users: a user sends feedback from the app, with screenshots and diagnostics, which opens a ticket; the operators read, reply to and close tickets; a reply lands in the user's inbox, beside the tool's own system messages, and the tool pushes it to their devices.

The capability needs a store, `db` or `postgres`, `session`, whose users send feedback and own an inbox, and `operators`, who answer: the generator's `new --with support` and `add support` bring them, with `serve`, and `db` when the tool has neither store. It is the runtime's part `support`. This topic is the contract of every client of it, an app in another language among them: `<name> help openapi` derives the same paths, bodies and answers from the runtime's types.

## The command

The tool mounts the runtime's `support` command in its command tree; the binary reads it, with its files, into the tool's `Request`, within the limits below, and `handle` has the runtime answer it, given who calls and the mode ([operators](help:operators)). The tool's `Answer` holds the runtime's reply ahead of any kind that would read its JSON; the tool's declaration of each command's needs delegates to the runtime's for `support`.

Who calls is one of three, from the tool's caller: a user, for a user's session; an operator, for an operator's credential or a local run; anyone, for an open command. A user is dispatched as an operator of the least role ([operators](help:operators)), so the role admits them, and the runtime refuses what is not theirs: `forbidden`.

## Paths, bodies and answers

Each verb is `POST /support/<verb>`. Its body is the tool's whole `Request`: the tool's own tag names `support`, and the support command's tag, `verb`, the subcommand, beside its flags. With the skeleton's `Request`, tagged `command`:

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
- They are the runtime's limits, which a constant of the tool's core may lower, each of them, never raise. The binary reads files with them, the server is held to them, and the tool's API takes them, the file's size and the number of screenshots, so a server refuses a sixth part `screenshot` `bad_request` and bounds the body by every part.

## Tickets and the inbox

- A ticket is `open` until support replies, `answered` once it has, and `closed` once `close` closed it; a reply to a closed ticket still reaches its user and leaves it closed. Feedback is never withdrawn, and a ticket never opened again: the user's next feedback opens another.
- The inbox and its unread state are the backend's, so every device of the user reads the same. The tool may put a message of its own, `kind` `system`, such as a renewal's reminder, beside support's replies; it pushes nothing.
- A tool that deletes a user's account deletes their support with it, by the runtime's call for it, never by naming its tables: `Support::delete_user` deletes the user's tickets, those tickets' files and their inbox in one transaction, and answers how many of each; `Support::delete_user_in` does the same with the tool's own transaction, the one that deletes the rest of the account, and goes with its commit or rollback. On Postgres the tool begins that transaction on the client itself (`BEGIN`), since a `postgres::Transaction` lends no client.
- Feedback is not a row of the audit, as a refresh is not: its request holds what the user gave and their files, which a row would keep whole. A mark read, a reply and a close are.

## Replies are pushed by the tool

The runtime has no push. The tool gives it a push of its own, which a confirmed reply calls once, inside the reply's transaction, before it commits, with the store's connection in that transaction, SQLite's or Postgres's: the push queues with it in the tool's own table, so a push is queued if and only if its reply is. Its refusal rolls the reply back, and the reply answers it. A plan never calls it. The tool sends what it queued after the commit, its own job.

## Personal fields

What the user gave is personal ([operators](help:operators), "Personal fields"): a ticket's `text`, each attachment's `name` and an attachment's `base64` are marked `text`, and an operator reads them `[redacted]` unless `--reveal` by a role that may. What support wrote, a reply's text and its plan, is never masked: the person reads a reply whole before confirming it.

## The store

The support tables are the runtime's, migrated after the tool's own steps, their version kept in `runtime_config`: `support_ticket`, `support_attachment`, the files' bytes beside their ticket, and `support_message`, the inbox.
