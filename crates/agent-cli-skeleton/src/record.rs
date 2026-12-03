//! A tool's `agent-cli.toml`, the record of what it chose: its name, the
//! skeleton it was made from, its capabilities, whether it is released, and
//! each rule it departs from with the decision that says why. A tool made by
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
    /// Released unless it says `release = false`.
    pub release: bool,
    pub departures: Vec<Departure>,
}

/// A rule a tool keeps otherwise, as a `[[departure]]` declares it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departure {
    /// The rule's code, as `agent-cli doctor` names it.
    pub rule: String,
    /// The decision record that says why, a path in the repository.
    pub adr: String,
}

/// What `text` records.
pub fn parse(text: &str) -> Record {
    let mut record = Record {
        release: true,
        ..Record::default()
    };
    // The `[[departure]]` being read, until the next table.
    let mut departure: Option<Departure> = None;
    let mut in_table = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            if let Some(done) = departure.take() {
                record.departures.push(done);
            }
            in_table = true;
            if line == "[[departure]]" {
                departure = Some(Departure::default());
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Some(departure) = departure.as_mut() {
            match key {
                "rule" => departure.rule = string(value),
                "adr" => departure.adr = string(value),
                _ => {}
            }
        } else if !in_table {
            match key {
                "name" => record.name = Some(string(value)),
                "skeleton" => record.skeleton = value.parse().ok(),
                "with" => record.with = list(value),
                "release" => record.release = value != "false",
                _ => {}
            }
        }
    }
    if let Some(done) = departure {
        record.departures.push(done);
    }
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
    let key = |line: &str| {
        line.split_once('=')
            .map(|(key, _)| String::from(key.trim()))
    };
    let top: Vec<&str> = text
        .lines()
        .take_while(|line| !line.trim().starts_with('['))
        .collect();
    let mut lines: Vec<String> = Vec::new();
    let mut added = false;
    for (index, line) in text.lines().enumerate() {
        let in_top = index < top.len();
        let starts = (in_top && key(line).is_some()) || (!in_top && index == top.len());
        if starts && !added {
            added = true;
            for (name, value) in &keys {
                if !top.iter().any(|line| key(line).as_deref() == Some(*name)) {
                    lines.push(format!("{name} = {value}"));
                }
            }
        }
        match keys
            .iter()
            .find(|(name, _)| in_top && key(line).as_deref() == Some(*name))
        {
            Some((name, value)) => lines.push(format!("{name} = {value}")),
            None => lines.push(String::from(line)),
        }
    }
    if !added {
        for (name, value) in &keys {
            lines.push(format!("{name} = {value}"));
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::{Departure, Record, parse, rewrite};

    #[test]
    fn it_reads_what_agent_cli_writes_and_each_departure() {
        let text = "# what\nname = \"plans\"\nskeleton = 2\nwith = [\"db\", \"jobs\"]\nrelease = false\n\n[[departure]]\nrule = \"flux\"\nadr = \"docs/adr/0001-x.md\"\n\n[[departure]]\nrule = \"fit\"\n";
        assert_eq!(
            parse(text),
            Record {
                name: Some("plans".into()),
                skeleton: Some(2),
                with: vec!["db".into(), "jobs".into()],
                release: false,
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
            }
        );
        let bare = parse("with = []\n[other]\nname = \"no\"\n");
        assert_eq!((bare.name, bare.with.len(), bare.release), (None, 0, true));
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
