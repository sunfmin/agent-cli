## In Rust

- The tool mounts the runtime's `SupportCommand` as `Support(SupportCommand)` in its clap tree; the binary reads it into `Support(SupportRequest)` of its `Request` with `command.request(LIMITS)`, and `handle` answers it with `Support::answer(&who, request, mode)`. Its `Answer` holds `Support(support::Reply)`, with `From<support::Reply>`; its `Operated` match delegates to `SupportRequest::needs` and `confirm`.
- `who` is `support::Who`: `Who::User(id)`, `Who::Operator` or `Who::Anyone`.
- The bodies above are those of the skeleton's `#[serde(tag = "command")]`, `SupportRequest` tagged `verb`.
- The limits are `support::LIMITS`, lowered with `LIMITS.lowered(text, screenshots, file)`; `Support::limited_to` holds the server to them, and the `Api` takes `files_up_to(LIMITS.file)` and `repeating("screenshot", LIMITS.screenshots)`.
- `Support::notify(user, text)` puts a system message in a user's inbox.
- The push implements `support::Push`, `queue(&self, tx, reply: &Pushed) -> Result<(), Refusal>`, given with `Support::pushing(push)`; `tx` is `Tx::Sqlite(&Connection)` or `Tx::Postgres(&mut Client)`.
- What the user gave is `support::Given`, marked `text`.
