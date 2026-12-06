## In Rust

- The runtime's feature is `operators`. A tool's own roles are given with `Operators::with_roles`, and a local run is `Operators::local()`.
- The tool's `Request` implements `operator::Operated`, one exhaustive `match` of its commands: `needs()` answers `Needs::read(role)`, `Needs::write(role)` or `Needs::irreversible(role)`; `confirm()` takes an irreversible command's `--confirm` out, `None` for any other. The runtime's `OperatorCommand` implements it; the tool's match delegates to it.
- Every command runs through `Operators::dispatch(&operator, path, request, |request, mode| handle(request, mode))`.
- The server's authenticator is `Operators::guard(open)`: its identity is `Option<Operator>`, `None` for a caller of an open command. `call.path` is the command's path.
- An answer's secret is marked `#[schemars(extend("x-secret" = true))]`.
- The mode is `Mode::Plan` or `Mode::Run`. A plan's lifetime is `Operators::planning_for`. The command flattens `operator::Confirm` into its arguments and its `Request` (`#[command(flatten)] #[serde(flatten)] confirm: Confirm`).
- The client sends `operator::headers(name)` with every call (`serve::call_with`); a tool whose profile is named otherwise sends `operator::headers_from(name, profile)`. A client build takes the runtime's `operator-command` feature.
- A personal field is marked `#[schemars(extend("x-personal" = "<kind>"))]`; `Operators::dispatch` masks. `--reveal` is `operator::Reveal`, flattened into the tool's global arguments; the role that may reveal is set with `Operators::revealing_to(role)`. The models a server admits may be given with `Operators::admitting_models`.
