//! A tool's `agent-cli.toml`, the record of what it chose: its name, the
//! skeleton it was made from, its capabilities, what it is released for and
//! whether it lives in a subdirectory of an existing repository,
//! each rule it departs from with the decision that says why, and each
//! file of its own that took a skeleton's change in its own words. A tool made by
//! hand has no `skeleton`. Only the form agent-cli writes is read: each value
//! on its key's line, a string, a number, `true` or `false`, or a list of
//! strings.

/// The file's path in the tool's repository.
pub const PATH: &str = "agent-cli.toml";

/// What `agent-cli.toml` records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub name: Option<String>,
    pub skeleton: Option<u32>,
    pub with: Vec<String>,
    pub release: Release,
    /// Written into a subdirectory of an existing repository, as
    /// `in_repo = true` says: the repository's root has its own gate, fits'
    /// configuration, factorium.toml and rolesmith.toml.
    pub in_repo: bool,
    pub departures: Vec<Departure>,
    pub taken: Vec<Taken>,
}

/// What a tool is released for, as `release` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Release {
    /// Every platform `agent-cli help release` names: `true`, or no `release`.
    #[default]
    Every,
    /// macOS alone: `"macos"`.
    Macos,
    /// Not released: `false`.
    Never,
}

/// A rule a tool keeps otherwise, as a `[[departure]]` declares it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departure {
    /// The rule's code, as `agent-cli doctor` names it.
    pub rule: String,
    /// The decision record that says why, a path in the repository.
    pub adr: String,
}

/// A file of the tool's own that took a skeleton's change in its own
/// words, as a `[[taken]]` records it: `upgrade` counts that skeleton's diff
/// there taken, as it counts one the file holds as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The file's path in the repository.
    pub file: String,
    /// The skeleton whose change it took.
    pub skeleton: Option<u32>,
}

/// The table being read, until the next one.
enum Table {
    Top,
    Departure(Departure),
    Taken(Taken),
    Other,
}

impl Table {
    /// Keeps in `record` what this table recorded.
    fn close(self, record: &mut Record) {
        match self {
            Table::Departure(departure) => record.departures.push(departure),
            Table::Taken(taken) => record.taken.push(taken),
            Table::Top | Table::Other => {}
        }
    }
}

/// What `text` records.
pub fn parse(text: &str) -> Record {
    let mut record = Record::default();
    let mut table = Table::Top;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let next = match line {
                "[[departure]]" => Table::Departure(Departure::default()),
                "[[taken]]" => Table::Taken(Taken::default()),
                _ => Table::Other,
            };
            std::mem::replace(&mut table, next).close(&mut record);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Table::Departure(departure) = &mut table {
            match key {
                "rule" => departure.rule = string(value),
                "adr" => departure.adr = string(value),
                _ => {}
            }
        } else if let Table::Taken(taken) = &mut table {
            match key {
                "file" => taken.file = string(value),
                "skeleton" => taken.skeleton = value.parse().ok(),
                _ => {}
            }
        } else if let Table::Top = table {
            match key {
                "name" => record.name = Some(string(value)),
                "skeleton" => record.skeleton = value.parse().ok(),
                "with" => record.with = list(value),
                "release" => {
                    record.release = match value {
                        "false" => Release::Never,
                        "\"macos\"" => Release::Macos,
                        _ => Release::Every,
                    }
                }
                "in_repo" => record.in_repo = value == "true",
                _ => {}
            }
        }
    }
    table.close(&mut record);
    record
}

/// A string's value: `"x"` is `x`.
fn string(value: &str) -> String {
    let unquoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
    String::from(unquoted.unwrap_or(value))
}

/// A list's strings: `["a", "b"]` is `a`, `b`.
fn list(value: &str) -> Vec<String> {
    let inner = value.strip_prefix('[').and_then(|v| v.strip_suffix(']'));
    inner
        .unwrap_or_default()
        .split(',')
        .map(|item| string(item.trim()))
        .filter(|item| !item.is_empty())
        .collect()
}

/// `with` as `agent-cli.toml` writes it: `["db", "jobs"]`.
pub fn written(with: &[&str]) -> String {
    let quoted: Vec<String> = with.iter().map(|name| format!("\"{name}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

/// `text` recording `name`, `skeleton` and `with`: each key's line
/// rewritten where it is, those missing added before the first key, or
/// before the first table; every other line as it was.
pub fn rewrite(text: &str, name: &str, skeleton: u32, with: &[&str]) -> String {
    let keys = [
        ("name", format!("\"{name}\"")),
        ("skeleton", skeleton.to_string()),
        ("with", written(with)),
    ];
    let table = |line: &&str| line.trim().starts_with('[');
    let head: Vec<&str> = text.lines().take_while(|line| !table(line)).collect();
    let at = head
        .iter()
        .position(|line| key(line).is_some())
        .unwrap_or(head.len());
    let mut rewritten: Vec<String> = Vec::new();
    for line in head.iter().take(at) {
        rewritten.push(String::from(*line));
    }
    for (name, value) in &keys {
        if !head.iter().any(|line| key(line) == Some(*name)) {
            rewritten.push(format!("{name} = {value}"));
        }
    }
    for line in head.iter().skip(at) {
        rewritten.push(
            match keys.iter().find(|(name, _)| key(line) == Some(*name)) {
                Some((name, value)) => format!("{name} = {value}"),
                None => String::from(*line),
            },
        );
    }
    for line in text.lines().skip_while(|line| !table(line)) {
        rewritten.push(String::from(line));
    }
    let mut text = rewritten.join("\n");
    text.push('\n');
    text
}

/// The key `line` sets, if it sets one.
fn key(line: &str) -> Option<&str> {
    line.split_once('=').map(|(key, _)| key.trim())
}

#[cfg(test)]
mod tests {
    use super::{Departure, Record, Release, Taken, parse, rewrite};

    #[test]
    fn it_reads_what_agent_cli_writes_and_each_departure() {
        let text = "# what\nname = \"plans\"\nskeleton = 2\nwith = [\"db\", \"jobs\"]\nrelease = false\n\n[[departure]]\nrule = \"flux\"\nadr = \"docs/adr/0001-x.md\"\n\n[[departure]]\nrule = \"fit\"\n\n[[taken]]\nfile = \"truefit.toml\"\nskeleton = 23\n\n[[taken]]\nfile = \"gate.sh\"\n";
        assert_eq!(
            parse(text),
            Record {
                name: Some("plans".into()),
                skeleton: Some(2),
                with: vec!["db".into(), "jobs".into()],
                release: Release::Never,
                in_repo: false,
                departures: vec![
                    Departure {
                        rule: "flux".into(),
                        adr: "docs/adr/0001-x.md".into()
                    },
                    Departure {
                        rule: "fit".into(),
                        adr: String::new()
                    },
                ],
                taken: vec![
                    Taken {
                        file: "truefit.toml".into(),
                        skeleton: Some(23)
                    },
                    Taken {
                        file: "gate.sh".into(),
                        skeleton: None
                    },
                ],
            }
        );
        let bare = parse("with = []\n[other]\nname = \"no\"\n");
        assert_eq!(
            (bare.name, bare.with.len(), bare.release),
            (None, 0, Release::Every)
        );
        assert_eq!(parse("release = true\n").release, Release::Every);
        assert_eq!(parse("release = \"macos\"\n").release, Release::Macos);
        assert!(!bare.in_repo);
        assert!(parse("release = false\nin_repo = true\n").in_repo);
    }

    #[test]
    fn rewrite_changes_only_its_keys_and_adds_those_missing_before_any_table() {
        let text =
            "# what\nskeleton = 2\nwith = []\nrelease = true\n\n[[departure]]\nrule = \"flux\"\n";
        assert_eq!(
            rewrite(text, "demo", 3, &["db", "jobs"]),
            "# what\nname = \"demo\"\nskeleton = 3\nwith = [\"db\", \"jobs\"]\nrelease = true\n\n[[departure]]\nrule = \"flux\"\n"
        );
        assert_eq!(
            rewrite("release = true\n", "a", 3, &[]),
            "name = \"a\"\nskeleton = 3\nwith = []\nrelease = true\n"
        );
        assert_eq!(
            rewrite("# only\n", "a", 3, &[]),
            "# only\nname = \"a\"\nskeleton = 3\nwith = []\n"
        );
    }
}
