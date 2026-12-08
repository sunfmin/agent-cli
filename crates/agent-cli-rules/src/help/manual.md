## In Rust

- The help library is [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help), from git, pinned to a commit; its crate docs say how. A help of a tool's own is a hand-written `about`, `long_about`, `after_help` or help string.
- Help is written as doc comments: on a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. The command tree is clap's, and a table's entries are its enum's variants: a variant without help does not compile.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree, which clap otherwise panics on only when a run reaches it.
- A constant's value is given with `.constant()`, and the check is `agent_help::check`.
- `skills/<tool>/SKILL.md` is written by hand, from the file shown above, which `agent-cli new` writes: no test or command generates it. agent-cli's own skill, its whole manual, is the exception, made for an agent without the tool installed: do not copy how it is made.
