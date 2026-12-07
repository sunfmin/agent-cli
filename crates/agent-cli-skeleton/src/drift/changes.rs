//! The rule `changes`: a tool with a store mounts the `changes` command, and
//! each of its writes appends what it changed. What a store, a mount, a
//! write and an append look like in a source is known only here.

use super::{Drift, Rule};
use crate::{
    lexed::{Source, identifiers, in_word},
    record::Record,
};

/// The start of the finding of a tool with a store that mounts no
/// `changes` command.
const UNMOUNTED: &str = "the tool has a store and mounts no `changes` command";

/// Whether `finding` is that the tool mounts no `changes` command: `next`
/// folds the store's other `changes` drift into its task.
pub fn unmounted(finding: &str) -> bool {
    finding.starts_with(UNMOUNTED)
}

/// The drift `changes` of the tool `name`, none without a store, its `code`
/// read with its string literals no call: first, when no source mounts the
/// `changes` command (names `ChangesCommand`, calls `Changes::answer` or
/// has a variant `Changes`, as [`mounts_changes`] reads), that
/// drift; then one for each function that commits a transaction
/// (`.commit()?` or `.commit().map_err(`, a commit whose failure it answers)
/// and appends no change (`.append(`), a write that leaves a
/// gap in `changes`, its fix pointing at the first when there is one, since
/// the appends are read by no command until it is mounted. A function is
/// read from its `fn` to the next; it appends when it calls a function of
/// its crate (the sources under one `src/`) that appends, itself or through
/// such a call. A write that commits outside a transaction is not seen,
/// nor a schema migration, which [`migrates`] the store, nor a wipe, which
/// [`wipes`] it: each owes none.
pub fn drifts(record: &Record, code: &[Source], name: &str) -> Vec<Drift> {
    if !stored(record, code) {
        return Vec::new();
    }
    let mounted = code.iter().any(|source| mounts_changes(&source.bare));
    let mut drifts = Vec::new();
    let mut writes = std::collections::BTreeSet::new();
    let unmounted = format!("{UNMOUNTED} (`{name} changes`)");
    let per_write = if mounted {
        String::new()
    } else {
        format!("adopt the changes log as one task with the finding \"{unmounted}\": ")
    };
    // Each function: its source, its line, its name, its body and its body
    // with whitespace dropped; it runs from its `fn` to the next, the last
    // to the end.
    let mut functions = Vec::new();
    for source in code {
        let (path, code, written) = (&source.path, &source.bare, &source.code);
        // Blanking keeps each character's place, not its bytes: a body's
        // text with its literals is found by its characters.
        let bytes: Vec<usize> = written
            .char_indices()
            .map(|(at, _)| at)
            .chain([written.len()])
            .collect();
        let at = |byte: usize| {
            bytes
                .get(code[..byte].chars().count())
                .copied()
                .unwrap_or(written.len())
        };
        let mut starts: Vec<usize> = code
            .match_indices("fn ")
            .map(|(at, _)| at)
            .filter(|at| {
                let before = code[..*at].chars().next_back();
                !before.is_some_and(in_word)
            })
            .collect();
        starts.push(code.len());
        for pair in starts.windows(2) {
            let &[start, end] = pair else {
                continue;
            };
            let body = &code[start..end];
            let name = identifiers(body).get(1).copied().unwrap_or_default();
            let line = code[..start].matches('\n').count().saturating_add(1);
            let text = written.get(at(start)..at(end)).unwrap_or_default();
            if migrates(text) || wipes(text) {
                continue;
            }
            let tight: String = body.split_whitespace().collect();
            functions.push((path.as_str(), line, name, body, tight));
        }
    }
    // The functions that append, by crate and name: those that call
    // `.append(`, then, until none is added, those that call one of their
    // crate's.
    let mut appending: Vec<(&str, &str)> = Vec::new();
    for (path, _, name, _, tight) in &functions {
        if tight.contains(".append(") {
            appending.push((crate_of(path), *name));
        }
    }
    let mut added = true;
    while added {
        added = false;
        for (path, _, name, body, _) in &functions {
            let key = (crate_of(path), *name);
            if !appending.contains(&key) && calls_any(body, key.0, &appending) {
                appending.push(key);
                added = true;
            }
        }
    }
    for (path, line, name, body, tight) in &functions {
        let owner = crate_of(path);
        let appends = tight.contains(".append(") || calls_any(body, owner, &appending);
        // A transaction's commit can fail, and the write answers it; a
        // method named `commit` that answers a value (a sha) is none.
        let commits = tight
            .split(".commit()")
            .skip(1)
            .any(|after| after.starts_with('?') || after.starts_with(".map_err("));
        if !commits || appends {
            continue;
        }
        writes.insert(*path);
        drifts.push(Drift::new(
            Rule::Changes,
            format!("{path}:{line}: `{name}` commits a transaction of the store and appends no change"),
            format!(
                "{per_write}append what the write changed before it commits, in its transaction: `transaction.append(&[changes::Edit::of::<T>(kind, id, from, to)?])?`, as `agent-cli help database` says; or declare a `[[departure]]` from `{}`",
                Rule::Changes.code()
            ),
            &[path],
        ));
    }
    if !mounted {
        let files: Vec<&str> = writes.into_iter().collect();
        let writes = drifts.len();
        drifts.insert(
            0,
            Drift::new(
                Rule::Changes,
                unmounted,
                format!(
                    "mount `changes`, as `agent-cli help database` says: a `Changes(ChangesCommand)` command answered by `changes::Changes::answer`, as `agent-cli new` with `db` or `postgres` writes it; then append in each write ({writes} found here) with `transaction.append(&[changes::Edit::of::<T>(kind, id, from, to)?])?`, one task; or declare a `[[departure]]` from `{}`",
                    Rule::Changes.code()
                ),
                &files,
            ),
        );
    }
    drifts
}

/// Whether a clap command enum of `code` (an `enum` under a `derive` that
/// names `Subcommand`), its comments and literals blanked, has a variant
/// `Changes`: an identifier at the enum's top level after its `{`, a `,` or
/// an attribute's `]`.
fn changes_variant(code: &str) -> bool {
    code.match_indices("derive(").any(|(at, _)| {
        let rest = &code[at..];
        let derived = rest.split(')').next().unwrap_or_default();
        let Some((_, body)) = rest
            .split_once("enum ")
            .and_then(|(_, e)| e.split_once('{'))
        else {
            return false;
        };
        if !identifiers(derived).contains(&"Subcommand") {
            return false;
        }
        let (mut depth, mut last, mut word) = (1_usize, '{', None);
        for (at, c) in body.char_indices() {
            if in_word(c) {
                if word.is_none() && depth == 1 && matches!(last, '{' | ',' | ']') {
                    word = Some(at);
                }
                continue;
            }
            if word.take().is_some_and(|from| &body[from..at] == "Changes") {
                return true;
            }
            match c {
                '{' | '(' | '[' => depth = depth.saturating_add(1),
                '}' | ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if !c.is_whitespace() {
                last = c;
            }
            if depth == 0 {
                return false;
            }
        }
        false
    })
}

/// Whether the function `text`, its literals kept, migrates the store's
/// schema: it sets the store's version, SQLite's `user_version` (by
/// `pragma_update` or `PRAGMA user_version =`) or Postgres' `store_version`
/// row (`UPDATE` or `INSERT INTO` it), as the runtime's own migration does.
/// Such a commit writes no row of the tool's, so it owes `changes` nothing.
fn migrates(text: &str) -> bool {
    let tight: String = text.split_whitespace().collect::<String>().to_lowercase();
    (tight.contains("pragma_update(") && tight.contains("\"user_version\""))
        || tight.contains("pragmauser_version=")
        || tight.contains("updatestore_versionset")
        || tight.contains("insertintostore_version")
}

/// Whether the function `text`, its literals kept, wipes the store: it
/// takes the tables a wipe empties (`.wiped_tables()`, on either driver's
/// `Store`) and deletes rows (`DELETE FROM`), as `agent-cli help database`
/// says a wipe does. Those tables hold `changes` itself: an append there
/// would write the user's data back into the log the wipe empties.
fn wipes(text: &str) -> bool {
    let tight: String = text.split_whitespace().collect::<String>().to_lowercase();
    tight.contains(".wiped_tables()") && tight.contains("deletefrom")
}

/// The crate of the source `path`: what comes before its `/src/`.
fn crate_of(path: &str) -> &str {
    path.split_once("/src/").map_or("", |(root, _)| root)
}

/// Whether the function `body`, of the crate `owner`, calls one of the
/// `functions` (by crate and name): the name, no identifier character on
/// either side, then `(`, not after `fn`.
fn calls_any(body: &str, owner: &str, functions: &[(&str, &str)]) -> bool {
    functions.iter().any(|(of, callee)| {
        *of == owner
            && !callee.is_empty()
            && body.match_indices(callee).any(|(at, _)| {
                let before = body[..at].chars().next_back();
                let defined = identifiers(&body[..at]).last() == Some(&"fn");
                body[at.saturating_add(callee.len())..]
                    .trim_start()
                    .starts_with('(')
                    && !before.is_some_and(in_word)
                    && !defined
            })
    })
}

/// Whether the tool has a store: `agent-cli.toml` records `db` or
/// `postgres`, or a source of its `code`, comments and strings aside, opens
/// the runtime's store or mounts `changes`. A driver in a manifest is none:
/// the tool may be a client of another tool's store.
fn stored(record: &Record, code: &[Source]) -> bool {
    record
        .with
        .iter()
        .any(|with| matches!(with.as_str(), "db" | "postgres"))
        || code
            .iter()
            .any(|source| opens_store(&source.bare) || mounts_changes(&source.bare))
}

/// Whether `code` names the runtime's store, `db::Store` or `pg::Store`,
/// by its path or in a group of it (`db::{self, Store}`), `db` and `pg` each
/// a whole identifier.
fn opens_store(code: &str) -> bool {
    let tight: String = code.split_whitespace().collect();
    ["db::", "pg::"].iter().any(|module| {
        tight.match_indices(module).any(|(at, _)| {
            let before = tight[..at].chars().next_back();
            if before.is_some_and(in_word) {
                return false;
            }
            let rest = tight[at..].strip_prefix(module).unwrap_or_default();
            match rest.strip_prefix('{') {
                Some(group) => {
                    identifiers(group.split('}').next().unwrap_or_default()).contains(&"Store")
                }
                None => rest
                    .strip_prefix("Store")
                    .is_some_and(|after| !after.starts_with(in_word)),
            }
        })
    })
}

/// Whether `code`, its literals blanked, mounts the `changes` command: names
/// `ChangesCommand`, calls `Changes::answer`, or has a [`changes_variant`],
/// the command a store of the tool's own mounts by hand.
fn mounts_changes(code: &str) -> bool {
    let tight: String = code.split_whitespace().collect();
    identifiers(code).contains(&"ChangesCommand")
        || tight.contains("Changes::answer")
        || changes_variant(code)
}
