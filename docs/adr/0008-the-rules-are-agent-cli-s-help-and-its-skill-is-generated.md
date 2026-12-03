# The rules are agent-cli's help, and its skill is generated from it

The rules of how a CLI is built here were a hand-written `skills/agent-cli/SKILL.md`. The owner asked for a tool instead (Felix, 2026-12-03, control-center session): "我想做一个创建 CLI 工具的命令行工具 … 目的是让 AI 只通过这一个工具，就知道按照我的方式怎么创建一个 CLI 工具。" Every design question after it was answered "按推荐".

So the binary `agent-cli` holds the rules, each a topic of its help, written with agent-help: the help is their one hand-written home. `skills/agent-cli/SKILL.md` is generated: its front matter, then `agent-cli help all`. A test of the binary fails when the committed file differs, naming the command that rewrites it, so the skill is never edited by hand.

The release rule keeps its five platforms (Felix, 2026-12-03, control-center session: "agent-cli 要支持 linux 和 windows") and says how the tap releases: `packaging/release.sh build` builds them on a Mac, and only the tap's release workflow signs and publishes the macOS binary.

## Considered Options

- **SKILL.md the source, put in the help by `include_str!`**: the help would be a copy of a document, not agent-help's own showcase.
- **SKILL.md shrunk to "install agent-cli and read `--help`"**: an agent without the tool would get no rules.

## Consequences

Its skill is the whole manual, not the few lines every other tool's skill is: the one place agent-cli departs from its own manual rule, named in its help. The generated skill and the topics' Markdown are code to docfit, ignored there; the test holds the skill, and the skill's size follows the manual's.
