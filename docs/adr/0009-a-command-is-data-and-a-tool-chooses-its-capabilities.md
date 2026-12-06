# A command is data, answered by one handle, and a tool chooses its database, server, jobs and streams

The owner (Felix, 2026-12-04, control-center session): "这个命令行工具，要对将来支持 API 和服务端运行友好，自然地能分成服务端和客户端调用，也能编译到一起，也能编译成两个一个服务端运行，一个客户端调用", "如果拆服务端的话，服务端基本要放一个数据库", "关于异步和长任务的执行也要支持，你看一下要怎么支持", "还有 流式的输入和输出 ……这些是可选的，有些不需要这个就不选", and on upgrades "做对齐升级". Every other answer was the recommended one.

So clap parses a command into a `Request`, one `handle(Request) -> Answer` answers it, and the binary carries the two in-process or over HTTP, whose bodies are the same types; exit code and HTTP status derive from the refusal, so local and remote answer the same.

A database, a server, jobs and streams are capabilities a tool chooses, recorded in its agent-cli.toml, their shared code one library, `agent-cli-runtime`, pinned by commit. The rules are agent-cli's help (topics handle, capabilities, database, serve, jobs, streams, alignment); the commands and runtime they name are not built yet, and the help says so.

## Considered Options

- **A database only in the server build**: local and remote would answer differently. It belongs to `handle`.
- **axum and tokio**: a large dependency a `handle` that reads the world each request does not need. The runtime's own threaded server (ADR 0033) and `ureq`.
- **The runtime generated into each tool**: code each repo edits cannot come back to one home. A library pinned by commit.
- **`doctor --file-issues` calling factorium**: factorium is the only one that files; drift goes out as `next --all`, through idle.
- **Departures read from decision records' prose**: prose cannot be checked; they are a declared list.

## Consequences

Belief 4 names the tool's own database as part of the world, the one exception to "no file only this tool understands". The output contract gains a stream's one object per line. The effect crate becomes a library holding `handle`, beside a thin binary crate. Until agent-cli has `new`, `add`, `doctor`, `next` and `upgrade`, a skeleton is written by hand.
