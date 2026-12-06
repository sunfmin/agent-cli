## In Rust

clap parses the command into the `Request`; `Request` and `Answer` are serde types in a pure crate, and `handle` is in the effect library crate. A tool that keeps them otherwise is drift, `handle` ([alignment](help:alignment)). The skeleton's core crate gives each this serde shape:

- `Request` is `#[serde(tag = "command", rename_all = "snake_case")]`.
- A command with verbs holds an enum of its own as one variant, `Session(SessionCommand)`, that enum tagged `#[serde(tag = "verb", rename_all = "snake_case")]`.
- A command with verbs and fields common to every verb keeps those fields once, beside its verb enum, the enum under `#[serde(flatten)]`: `Store { #[serde(flatten)] verb: StoreVerb, dir: Option<String> }`, `StoreVerb` tagged `verb` as above, is still one object, `{"command": "store", "verb": "push", "dry_run": false, "dir": null}`. Without `flatten` the verb is an object of its own, nested under its field's name. Flux checks a core crate with `flatten` in it as without: the template's `Purge` flattens its `Confirm` in.
- `Answer` is `#[serde(untagged)]`: JSON read back is the first variant whose fields fit it.
- A refusal is the variant `Refused`, each `code` a `Refusal`, `#[serde(rename_all = "snake_case")]`: the variant's name in snake case.
