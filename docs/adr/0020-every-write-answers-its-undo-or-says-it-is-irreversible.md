# Every write answers its undo, or says before it runs that it has none

The rules made every write idempotent, gave it `--dry-run`, and let the next run finish a killed one, but said nothing of how a write is taken back. TAOUP asks it of every install, that `uninstall` "should completely and perfectly reverse a make install" (ch. 15.4, http://www.catb.org/esr/writings/taoup/html/ch15s04.html).

It says "If reversion is difficult or unreliable, it's hard to risk making changes at all" (ch. 15.5, http://www.catb.org/esr/writings/taoup/html/ch15s05.html); and "Any confirmation prompts at all may be a sign that what your interface really needs is an undo command" (ch. 11.9, http://www.catb.org/esr/writings/taoup/html/ch11s09.html).

An agent that may not ask (belief 5) needs the undo more than a person does: it is what lets it act instead of stopping.

So a write that changed something answers `undo` beside `changed`: the command lines, in order, that put the world back as it was, built in the pure crate from what the write decided, each itself a write of the tool under the same rules. A write that changed nothing answers no `undo`. A write that cannot be undone says so in its help and answers `"undo": null` with `irreversible` saying why, and its `--dry-run` answers the same, so the caller knows before it runs. `help state` holds the rule, and `help checklist` a line for it.

An undo restoring a secret never carries it, as a line lands in argv and logs: the write keeps the old value sealed, its line naming that copy (`<tool> restore <ref>`, still `Undo::Lines`); keeping none, it is irreversible.

agent-cli-runtime's `Undo` is the field's one type: absent when nothing changed, the lines, or `null`. `job cancel` and `job resume` answer it `null`, each with its reason: neither can be taken back. The skeleton's sample write, `add`, answers `<name> remove <id>`; `remove`, a write the sample gains for it, answers `<name> add --id <id> -- '<text>'`, so each restores the store exactly, the entry's id included. The sample's test runs each write, then its `undo`, and finds the store as before, each dry run answering what its write does.

## Considered Options

- **A secret's undo reading it on stdin**: its runner holds no copy; **always irreversible**: an agent stops where a sealed copy lets it act.
- **A confirmation instead of an undo**: an agent is never asked, so a prompt only stops it; TAOUP reads a prompt as the sign an undo is missing.
- **`remove`'s undo as `add <text>` alone**: the entry would come back under the next free id, not its own, and the world would not be as it was; hence `add --id`, refused `id_taken` when another entry holds the id.
- **Each undo as a list of arguments**: unambiguous, but not what a caller runs; a command line, its text quoted for a POSIX shell, is.

## Consequences

`JobState` gains `undo` and `irreversible`; `job resume` now answers `"changed": true`. The sample's `fill`, a job, and job submission in general answer no `undo` yet: a job's own answer is where its command's would go.
