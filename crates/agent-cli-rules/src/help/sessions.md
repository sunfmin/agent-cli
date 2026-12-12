## In Rust

- The login, once it has verified the user, calls `Sessions::issue(user)` and answers the session it returns. `Sessions::lasting(access, refresh)` sets both lifetimes, the only way to: no environment variable or configuration changes them, and the skeleton's login does not call it, so a tool `agent-cli new` made keeps 15 minutes and 30 days until its own code says otherwise, and the login's path is listed among `Bearer`'s open commands.
- The tool mounts the runtime's `SessionCommand` as `Session(SessionCommand)` in its clap tree and its `Request`, and answers it with `Sessions::answer`. The bodies above are those of the skeleton's `#[serde(tag = "command")]`, `SessionCommand` tagged `verb`.
- `Sessions::answer` answers a `Reply`, untagged: `Issued(Issued)` for a refresh, `Ended(Ended)` for a logout or revoke. The tool's `Answer` holds it as a variant, `Session(Reply)`, ahead of any variant that would read its JSON, with `From<Reply>` so `Sessions::answer(command)` answers it.
- A Rust client takes the runtime's feature `session-command` alone, the command and its answers, `Issued` and `Ended`, with no store, and sends `Request::Session(SessionCommand::Refresh { refresh })` with `serve::call`.
- `Sessions::bearer(&["/login"])` is the tool's `Authenticator`: its identity is `Option<String>`, `None` for a caller of an open command.
