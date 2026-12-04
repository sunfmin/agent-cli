Help is the only manual, written with [agent-help](https://github.com/sunfmin/agent-cli/tree/main/crates/agent-help); its crate docs say how.

A tool whose help is not on agent-help yet (a hand-written `about`, `long_about`, `after_help` or help string of its own) is moved onto it first, in a commit of its own, before the change that touches its help: agent-help from git, pinned to a commit, and every existing command's and refusal code's text moved where its fact lives.

## Where it lives

- Help is Markdown, written as doc comments on the type that is each fact's one home: a subcommand's clap struct or variant, a refusal code's enum variant, a topic's type. It is assembled when the tool is built; nothing is copied by hand.
- The types list the facts: clap's command tree and a table's enum variants, never a link-time collection. A fact left out is a failure, never a silent gap: a variant without help does not compile, a command without text fails `check`.
- A test calling `Cli::command().debug_assert()` refuses a malformed command tree (a clashing flag, a duplicate name), which clap otherwise panics on only when a run reaches it.
- The answer is the Markdown as written: no rendering, no wrapping, no width. Write each paragraph on one line.

## What it answers

- `--help` answers the index: the tool's own text, then each command's line under its group, then each topic's line. `<command> --help` answers that command whole, `help <topic>` that topic, `help all` the whole manual; `-h` answers what `--help` does. What belongs to no command (how to sign in, the errors' shape, a concept every command shares) is a topic.
- A command's line in the index is the first line of its text; a topic's, the first sentence of its Markdown, so a topic opens with one. The tool's own text sends the reader to `<command> --help` before a command's first run.
- The manual says: what it is, what it needs, what to run first, the commands grouped by who runs them, the rules to know first, and every departure from the output contract.
- A command's help says: when to run it, what it reads and writes, what it answers (every key, with an example object), what it may refuse, what trips you up. Who runs it is its group, declared where it is defined.
- A command's or topic's help is written as a page of its own: its sections are `##` headings, the title left to the manual, which nests them under wherever it places that help.

## What it never does

- A number, an exit code or a code list is written once, in code, and placed in help by a placeholder. A message names a topic by its topic reference, never by its name written out.
- agent-help leaves a placeholder inside a `.constant()` value as written: substitute it yourself, and a test asserts no help text holds `{const:`.
- Help names nothing its reader cannot open: no ADR numbers, no repository paths, no internal documents. The reader has the binary and its help, nothing else.

## Shipping it

- Every tool ships `skills/<tool>/SKILL.md`: a description of when to use it and a few lines that send the agent to `--help`, the index, nothing more.
- `agent_help::check` is the one test that keeps the manual whole: every command has text and a group, every placeholder and topic link names something, every topic opens with a sentence, none is named `all`, no shared flag is declared by hand, and no command takes more than {const:MAX_OPTIONS} options of its own, its field flags aside ([compose](help:compose)).
- When a command changes, its help changes in the same commit.
- Test it as a stranger: from `--help` and the command's `--help` alone, could an agent that never saw the tool run it?
