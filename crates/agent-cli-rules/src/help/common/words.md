Terms go in `GLOSSARY.md` and decisions in `docs/adr/`: see the skill `domain-modeling`.

Each document is registered in `docfit.toml` under its kind, which says how `docfit check` holds it (`docfit check --help`): the generator's `new` has `docfit init` register the README as `readme` and the tool's skill as `skill`; a decision record is `adr` and `GLOSSARY.md` is `glossary`. Markdown compiled into the tool, as its help, is code, not a document: list it under `ignore` in `docfit.toml`.

Module and interface comments: see the skill `comments-first`.
