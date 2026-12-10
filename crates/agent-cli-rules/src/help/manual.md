## In Rust

- The help library is [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help), from git, pinned to a commit ([bump](help:bump)). A help of a tool's own is a hand-written `about`, `long_about`, `after_help` or help string.
- A tool wires it as below; nothing else in agent-help needs reading for this. A topic is an empty struct deriving `Topic`, its name kebab-case and never `all`, its Markdown its doc comment, or a file of its own by `#[doc = include_str!("<name>.md")]`. `agent_help::binary!` names the binary once, at the root of the crate that derives topics: a crate deriving one without it fails to compile, not finding `__AGENT_HELP_BINARY`. A message names a topic by `<Topic>::REFERENCE`, which prints `<binary> help <name>`. A table is an enum deriving `agent_help::Help`, each variant's doc comment its entry, placed in a command's text by a placeholder, in braces, of `table:` and the name `.table()` gives it; a constant, of `const:` and its name.

  ```rust
  use agent_help::{Help, Topic};

  agent_help::binary!("<tool>");

  /// Run `<tool> login` once; it keeps the token in the keychain.
  #[derive(Topic)]
  #[topic(name = "sign-in")]
  struct SignIn;

  /// Why `<tool>` refused a request.
  #[derive(agent_help::Help)]
  enum Refusal {
      /// The name is taken by another plan.
      NameTaken,
  }

  /// The most plans a store keeps.
  const MAX_PLANS: u32 = 10;

  /// `cli` is clap's tree, `Cli::command()`.
  fn help(cli: clap::Command) -> Help {
      Help::new(cli)
          .topic::<SignIn>()
          .table::<Refusal>("refusal")
          .constant("MAX_PLANS", MAX_PLANS)
  }

  fn main() {
      assert_eq!(SignIn::REFERENCE.to_string(), "<tool> help sign-in");
      let _ = help(clap::Command::new("<tool>"));
  }
  ```

  The tool parses with `help(Cli::command()).clap()`, clap's tree whose every `--help` and `-h` answers from the manual, and which is an error, before any run, when the manual is broken. Its `help <topic>` command prints `.topic_help(topic)`, which answers `all` with the whole manual, and a bare `help` prints `.index()`. Each is a `Result` whose error says what to fix.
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
