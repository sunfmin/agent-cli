# Support is a capability, its help is the contract, and the tool pushes a reply in its transaction

Customer support's backend had two copies that disagreed: imealagent's server built its own (feedback as files, several screenshots, an inbox, replies an operator confirms), and agent-xcode's `help support` wrote the app's side another way (one base64 screenshot, other answers), so an app made with `agent-xcode new --with support` could not talk to imealagent's server. The owner decided (2026-12-06): "support moves into agent-cli as a capability", its contract in one home.

- **A capability of the runtime**, `support`, beside `session` and `operators`, which it brings: its users send feedback and own an inbox, its operators answer. What it decides (limits, a ticket's state, who reads which inbox) is in `agent-cli-runtime-pure`, checked by Flux.
- **The contract is `agent-cli help support`**: every path, body and answer, and `<name> help openapi` derives the same from the runtime's types. A client, agent-xcode's among them, follows it; the commands and answers start from imealagent's, the ones that ran against a store.
- **One mount, `support <verb>`**, at `/support/feedback`, `inbox`, `read`, `tickets`, `show`, `attachment`, `reply`, `close`: a tool mounts one command, and an app reaches every path under one prefix, as agent-xcode's already did.
- **Files are file parameters**, not base64 in JSON: each screenshot a part of a multipart body, several under one name, which `Api::repeating` lets a server count and bound.
- **The limits are constants a tool may lower**: 4000 characters, 5 screenshots and one diagnostics file, 8 MiB each.
- **The inbox is the backend's**, its unread state too, and holds `reply` and `system` messages, so a tool's own reminders share it.
- **A reply is irreversible**, planned through `operators`, and a plan writes nothing.
- **Pushing is the tool's**, since the runtime has no push: a trait, `support::Push`, called once for each reply sent, inside its transaction, with that transaction's connection, so the tool queues the push in its own table and a push exists if and only if its reply does.

## Considered Options

- **The push as a callback after the commit**: a crash between the two sends a reply never pushed, or a push of a reply rolled back; a queue written in the transaction has neither.
- **The push called in the plan too, rolled back with it**: a plan could say how many devices it reaches, but every plan would run the tool's code, and a confirm would call it twice.
- **An outbox table of the runtime's, which the tool drains**: one more table and schema for every tool, and each tool's push already has its own queue (imealagent's devices and APNs).
- **Two mounts, `feedback`/`message` for users and `ticket` for operators, as imealagent had**: two commands for one capability, and paths an app already calls otherwise.

## Consequences

`agent-cli new --with support` writes it (the skeleton's `support` sections): the core's `Request` and `Answer` hold the runtime's, the service gives its `Push`, a row of its own `push` table, and the sample's tests run a user's feedback, a planned and confirmed reply, masking and the inbox on each store. Feedback is not audited: its request holds what the user gave. imealagent moves onto it, and agent-xcode's client follows `help support`, each in its own issue.
