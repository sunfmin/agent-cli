# A write appends its changes and a read answers its cursor

A tool answered what its store holds, not what changed: a caller that had to notice a change read the whole store again and again. The owner decided (2026-12-06) that every tool with a store keeps its changes and answers them from a cursor, so an agent, and later a GUI, follows state without polling.

- **Part of every store**, not a capability an opt-in would leave the GUI without; apart from `operator_audit`, which keeps who called what, whole and never pruned, where the changes keep what the store became, masked and pruned.
- **One row per thing a write changed, in its transaction**: `{cursor, at, kind, id, from, to}`, masked by the type's personal marks. A dry run, a `"changed": false` write and a rolled-back one append none.
- **The cursor is opaque** (the owner's amendment): a tool whose store is an append-only log, as factum is, answers its events as its changes, `{cursor, at, kind, id, event, data}`, and keeps no second table; on the runtime's table the cursor is the `seq` as text. Every change has `cursor`, `at`, `kind`, `id`.
- **A read answers its cursor**, in the same transaction as its data (`REPEATABLE READ` on Postgres): read once whole, then follow on with no gap and nothing twice.
- **On Postgres an append takes `LOCK TABLE changes IN EXCLUSIVE MODE`** to its commit, so changes commit in seq order and a reader past N+1 never skips an N that commits later. Writers append in turn; readers do not wait.
- **Kept 7 days**, a setting in the store's config, pruned by the write that appends. A cursor older is refused `cursor_expired`: read whole again.
- **`changes --follow` is a stream**, polled as `job follow` is, so `db` and `postgres` bring `stream`.

## Considered Options

- **Read only below `pg_snapshot_xmin`**: no lock between writers, but the cursor would carry a transaction id, and any long transaction would stall every reader.
- **An integer `seq` for every store**: factum would keep its log twice, and its position is two numbers.
- **The runtime's own tables appending too**: a job has `job follow` and an operator's write its audit row; left until a caller needs it.

## Consequences

`agent-cli new` with a store writes the pattern: `add`, `remove` and `fill` append their change, `get` and `db export` answer the cursor, and the sample's tests run `changes`, `--since` and `--follow`. A follower learns its reader left at the next change it cannot print.

This repository declares a departure from `doctor`'s `changes`: agent-cli has no store of its own, and the commits `doctor` reads here are the runtime's, its migrations and its tables of jobs and sessions, which append none.
