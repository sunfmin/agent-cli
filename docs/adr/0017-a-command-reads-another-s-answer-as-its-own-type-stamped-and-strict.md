# A command reads another's answer as its own type, stamped with kind and version, and strictly

The rules said what a command prints and nothing of what it reads from another command, so when one command's answer had to become another's input the shape was designed ad hoc, each time. The output contract's root is McIlroy's maxim, which is about exactly this: "Expect the output of every program to become the input to another, as yet unknown, program" (BSTJ 57(6), 1978, Foreword; *The Art of Unix Programming*, ch. 1.6, http://www.catb.org/esr/writings/taoup/html/ch01s06.html).

TAOUP adds that "the protocol for passing data is simply the receiver's input format" (ch. 7.2), that "it is the specifications that should be generous, not their interpretation" (ch. 1.6, McIlroy against Postel), and its Rule of Extensibility: "Always, always either include a version number, or compose the format from self-contained, self-describing clauses" (ch. 1.6).

So a command that takes another's answer reads it as one JSON object, from a file argument or `-` for stdin, its type the producing command's answer type from that tool's pure crate: the receiver's input format is the producer's output type, with no second schema to drift. An answer read by another program names `kind` and a format `version`, constants of its type (`input::Format`), printed beside its fields by `input::Stamped`.

The reader, `agent_cli_runtime::input::read`, refuses another kind, another version and any field the type lacks, each a code of the runtime's `Refusal` table with its fix; the type derives `deny_unknown_fields`, and the reader also compares the fields read with those the type prints, so a type that forgets it is held all the same. A key that names what the next command takes is named as that argument.

`agent-cli doctor` holds the reader as the one way in: rule `compose` finds a source, its tests aside, that parses JSON from stdin in one statement or from a binding read from stdin. It reads text, not types, so a tool that must parse raw JSON from stdin declares a `[[departure]]` with its own decision record.

## Considered Options

- **A rule in the help alone**: nothing holds it, and the next composition is designed ad hoc again.
- **Ignore unknown fields, as Postel would**: a field the reader drops may be the one that changes what the answer means; a version raised is the producer's way to say so, and a refusal the reader's.
- **A schema file beside each answer**: a second home of the type, kept in step by hand.
- **Kind and version as fields of each answer type**: every type repeats them, and a reader could build one with any value; as constants of `Format` they are written once and printed only by `Stamped`.

## Consequences

The runtime has a feature `input`. The skeleton is at version 7: its `db` pattern's `add` answers `{"kind": "<name>.added", "version": 1, "id", "changed"}`, and `get <answer>` reads it, `<name> add <text> | <name> get -`.
