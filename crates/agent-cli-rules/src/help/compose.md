## In Rust

- The reader's type derives `deny_unknown_fields`.
- The one reader is `agent_cli_runtime::input`, the runtime's `input` feature: `input::read::<T>(path)` reads `T`, a type of the pure crate that implements `input::Format` (its `KIND` and `VERSION`); the producer's `Answer` holds it as `input::Stamped<T>`, which prints its kind and version.
- The heading of fields is `agent_help::FIELDS` (`help_heading = agent_help::FIELDS`).
- The shared flags are agent-help's types, flattened in with `#[command(flatten)]`: `agent_help::DryRun`, `--dry-run`; `agent_help::Db`, `--db <PATH>`; `agent_help::All`, `--all`. The check is `agent_help::check`.
