Every command prints exactly one JSON object on stdout, or a stream command one per line, the last its answer: that is the output contract.

- A failure is `{"error": "…"}` and a non-zero exit. Warnings go to stderr.
- An expected outcome is an answer with exit 0, not an error.
- An error names every fault at once, each with the line that fixes it.
- A stream command prints one `{"event": …}` per line before its answer, and its exit code is derived from that last line ([streams](help:streams)).
- Any exception to these is named in the top-level help.

## Refusals

- Every refusal is an entry of one table in a pure package, its table of refusal codes: its code is the entry's name, its help is written on the entry, and it carries what its fix needs.
- The answer names the fix as a key, not inside prose: `{"error": "<summary>", "faults": [{"code", "message", "fix"}]}`. `doctor` answers `findings`, each `{"finding", "fix"}`.
- A refused command changes nothing.
- Collect every fault before answering; stop early only where past a fault nothing more can be known (a broken byte stream).
- A command whose job is to fail a hook (a `check`) may exit non-zero on its finding: give it its own exit code, distinct from refusals, keep the refusal's shape, and name it in the top-level help. Exit codes are constants, placed in help by a placeholder.
- The exit code, and for a served command the HTTP status, is derived from the refusal in the pure package, never chosen where it is printed ([handle](help:handle)).
