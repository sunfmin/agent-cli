## In Rust

- The help library is [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help), from git, pinned to a commit; its crate docs say how. A help of a tool's own is a hand-written `about`, `long_about`, `after_help` or help string.
- Help is written as doc comments: on a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. The command tree is clap's, and a table's entries are its enum's variants: a variant without help does not compile.
- A topic, `<tool> help <topic>`, is an empty struct deriving `agent_help::Topic`, its Markdown a file of its own under `src/help/`, and it is added to the manual where the tool builds its `Help`. The crate deriving it names its binary once, at its root, with `agent_help::binary!("<tool>")`; without it the derive fails to compile. The file opens with the sentence the index shows, its sections `##` headings and no title of its own, which the manual writes:

  ```rust,ignore
  use agent_help::{Help, Topic};

  // At the crate root (lib.rs or main.rs), once.
  agent_help::binary!("<tool>");

  #[doc = include_str!("help/<topic>.md")]
  #[derive(Topic)]
  #[topic(name = "<topic>")]
  struct TopicName;

  // Where the tool builds its manual.
  Help::new(<Cli as clap::CommandFactory>::command()).topic::<TopicName>()
  ```

  A message names the topic by `TopicName::REFERENCE`, which reads `<tool> help <topic>`.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree, which clap otherwise panics on only when a run reaches it.
- A constant's value is given with `.constant()`, and the check is `agent_help::check`.
- `skills/<tool>/SKILL.md` is written by hand, from the file shown above, which `agent-cli new` writes: no test or command generates it. agent-cli's own skill, its whole manual, is the exception, made for an agent without the tool installed: do not copy how it is made.
