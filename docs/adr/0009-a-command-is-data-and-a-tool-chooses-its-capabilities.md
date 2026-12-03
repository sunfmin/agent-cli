# A command is data, answered by one handle, and a tool chooses its database, server, jobs and streams

The owner asked that every CLI be ready for an API and a server (Felix, 2026-12-04, control-center session): "这个命令行工具，要对将来支持 API 和服务端运行友好，自然地能分成服务端和客户端调用，也能编译到一起，也能编译成两个一个服务端运行，一个客户端调用", and "如果拆服务端的话，服务端基本要放一个数据库". Then: "关于异步和长任务的执行也要支持，你看一下要怎么支持", "还有 流式的输入和输出 ……这些是可选的，有些不需要这个就不选", and on upgrades "做对齐升级". Every other design answer was the recommended one.

So a command is data: clap parses it into a `Request`, one `handle(Request) -> Answer` answers it, and the binary only carries the two, in-process or over HTTP, whose bodies are the same types. The exit code and the HTTP status are derived from the refusal, so a local run and a remote call answer the same. `handle` reads only its own machine; what the caller's machine holds travels in the `Request`.

A database, a server, jobs and streams are capabilities a tool chooses and records in `agent-cli.toml`; the reusable part of each is one library, `agent-cli-runtime`, pinned by commit. The database belongs to `handle` (SQLite, WAL, a write one transaction, migrations an ordered list in a pure crate, a newer store refused). Three builds of one binary name come from cargo features; HTTP/1.1 with `tiny_http` and `ureq`, no async runtime; `serve` listens on loopback only until a tool decides its auth. A job is a database row run by its own process under a lease, in checkpointed steps. A stream prints NDJSON, its last line the answer. `agent-cli doctor` and `next --all` answer drift; a departure declared in `agent-cli.toml` with its decision is none.

The rules are written in agent-cli's help (topics `handle`, `capabilities`, `database`, `serve`, `jobs`, `streams`, `alignment`, and the changed `beliefs`, `state`, `output`, `crates`, `release`). The commands and the runtime they name are not built yet; the help says so, and is followed by hand until they are.

## Considered Options

- **A database only in the server build**: a local run and a remote call would answer differently, and splitting would only move where the file lives. The database is in `handle`, local or served.
- **axum and tokio**: an async runtime is a large dependency, and a `handle` that reads the world each request needs none. `tiny_http` and `ureq`; swapping the transport leaves `Request` and `Answer` as they are.
- **The runtime generated into each tool, merged on upgrade**: code each repo edits cannot be brought back to one home. A library pinned by commit makes an upgrade a bump.
- **`doctor --file-issues` calling factorium**: factorium is the only one that files. Drift reaches the workers as `next --all`, through factorium's idle.
- **Departures read from decision records' prose**: prose cannot be checked. They are a declared list in `agent-cli.toml`.

## Consequences

Belief 4 now names the tool's own database as part of the world, and "no file only this tool understands" has that one exception, its schema declared in code and exportable. The output contract gains the stream command's one object per line. The effect crate becomes a library holding `handle`, beside a thin binary crate. Until agent-cli has `new`, `add`, `doctor`, `next` and `upgrade`, a tool's skeleton and its `agent-cli.toml` are written by hand.
