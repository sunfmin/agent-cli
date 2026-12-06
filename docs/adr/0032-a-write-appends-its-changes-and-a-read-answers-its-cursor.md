# A write appends its changes and a read answers its cursor

A tool could answer what its store holds, not what changed in it since a moment ago: a caller that had to notice a change read the whole store again and again, and each tool wrote its own polling (factorium's `issue wait` looked at each issue once a second). The owner decided (2026-12-06) that a tool with a store keeps its changes and answers them from a cursor, so an agent, and later a GUI, follows state without polling the whole store.

- **Part of the store, not a capability**: every tool with `db` or `postgres` keeps them. What changed is a fact of every store, and an opt-in would leave the GUI to come without it.
- **Apart from `operator_audit`**: the audit keeps who called what, refusals and reveals included, whole and never pruned; the changes keep what the store became, masked, and are pruned. One table would keep both promises badly.
- **One row per thing a write changed, in the write's transaction**: `{cursor, at, kind, id, from, to}`, appended only when the write changed something, so a dry run, a write that changed nothing and a rolled-back write append none, and no reader sees a change whose write did not commit. `from` and `to` are masked by the marks of the thing's type, as answers are, so the store never keeps a personal field whole.
- **The cursor is opaque**: a string the tool hands out and takes back. The owner's amendment, from factorium's store: factum is an append-only log, its position two numbers, and it already reads its log from a position on with the promise that no later commit lands before the last one returned. So a tool whose store is such a log answers its events as its changes, `{cursor, at, kind, id, event, data}`, and keeps no second table; on the runtime's table the cursor is the `seq` as text.
- **A read answers its cursor**, read in the same transaction as its data (`REPEATABLE READ` on Postgres), so a caller reads once whole and then follows on with no gap and nothing twice.
- **On Postgres, an append takes the table's lock**, `LOCK TABLE changes IN EXCLUSIVE MODE`, held to its commit: changes commit in the order of their seqs, so a reader that read N+1 never skips an N that commits later. Writers append in turn; readers do not wait.
- **Kept 7 days**, a setting in the store's config, pruned by the write that appends, never by a daemon. A cursor older than what is kept is refused `cursor_expired`: read whole again.
- **`changes --follow` is a stream**, polled every 20 ms as `job follow` is, so the runtime's `db` and `postgres` bring `stream`, and every skeleton with a store takes a stream's reader and events in `handle`.

## Considered Options

- **Read only below the oldest open transaction's position** (`pg_snapshot_xmin`): no lock between writers, but a cursor would then carry a transaction id beside the seq, and a reader would answer nothing past a long transaction of any kind, the tool's or not.
- **An integer `seq` for every store**: factum would keep a second table beside its log, the same fact twice, and its position does not fit one integer.
- **A capability a tool opts into, or each tool's own**: what each tool has today, a poll of the whole store.
- **The runtime's own tables appending too**: a job already has `job follow` and an operator's write its audit row; a later issue adds them if a caller needs them.

## Consequences

`agent-cli new` with a store writes the pattern: `add`, `remove` and `fill` append their entry's change, `get` and `db export` answer the cursor, and `changes` answers and follows them; the sample's tests run `changes`, `--since` and `--follow` on each store. A follower learns its reader left at the next change it cannot print. A store's export holds its table `changes` and its cursor.
