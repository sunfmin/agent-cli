The process holds nothing: the truth lives in the world (files, other CLIs, the tool's own database), and each request reads it again, never from memory.

- No daemon state, no cache that is the truth, no file only this tool understands. The one exception is the tool's own database, its schema declared in code and exported as JSON by a command ([database](help:database)).
- Every write is idempotent: run twice, same world.
- Kill it anywhere and the next run finishes the job from what it reads.

## Writes

- A write is whole: to a temp file beside the target, flushed, renamed over it, so a kill leaves the old file or the new. A write to the tool's own database is one transaction instead.
- Writes that may run at once take an exclusive lock on a file of its own (the rename replaces the target's inode); a read needs none. Without a lock, the help says to run one at a time.
- Writing what is already there changes nothing, version included, and answers `"changed": false`.
- A write to the tool's own store that changed something appends its changes in its transaction, and a read answers the store's cursor, so a caller follows on from it with `changes --since` ([database](help:database)).
- A write answers `changed` and takes `--dry-run`, which answers what the write would and writes nothing. It decides from its arguments alone, reading no credential or environment, so it runs and is tested without them; a write to the tool's own database decides from the store too ([database](help:database)). A tool that only reads needs no dry run.
- A write that changed something answers `undo` beside `changed`: the command lines, in order, that put the world back as it was, built in the pure crate from what the write decided. A write that changed nothing answers no `undo`, and `--dry-run` answers the `undo` the write would. Each line is itself a write of the tool, under these same rules: idempotent, with `--dry-run`, answering its own `undo`. An agent that may not ask acts on a write it can take back ([beliefs](help:beliefs)); to make a delete undoable, keep what it deletes.
- An `undo` line never carries a secret value: a command line lands in argv and in its caller's logs. A write whose undo would restore one keeps what it replaces or deletes sealed, never in plaintext, and its line names that copy without its value (`<tool> restore <ref>`); a write that keeps no sealed copy is irreversible, as below. A line that reads the value on stdin is no undo: whoever runs it holds no copy to give.
- A write that cannot be undone (it sent something out, it deleted what it holds no copy of) says so in its help, and answers `"undo": null` with `irreversible` saying why; its `--dry-run` answers the same, so the caller knows before it runs. With agent-cli-runtime the field is its `Undo`, which its `job cancel` and `job resume` answer.
