//! The rule `model`: a model `truefit.toml` declares is checked by
//! `truefit model` in the stage `agent-cli help gate` names for it, the
//! script `factorium.toml`'s `[gate] slow` names where there is one,
//! `gate.sh` where there is none, and its record is in `[gate] regenerated`.
//! How a model, a stage and the record are written in those files is known
//! only here.

use super::{Drift, Rule};
use crate::Tree;

/// The record `truefit model` rewrites on each run.
const RECORD: &str = ".truefit/models/*.json";

/// The drift `model` of `tree`: none when its `truefit.toml` declares no
/// `[[model]]`; else one when the stage's script runs no `truefit model` (on
/// a line of its own, not a comment), naming the models and the script, and
/// one when a `factorium.toml` lists no [`RECORD`] in `[gate] regenerated`.
/// With no `factorium.toml`, as in a subdirectory of a repository whose
/// root holds it, `gate.sh` is the stage and no `regenerated` is asked for.
pub fn drifts(tree: &impl Tree) -> Vec<Drift> {
    let Some(truefit) = tree.read("truefit.toml") else {
        return Vec::new();
    };
    let models = models(&truefit);
    if models.is_empty() {
        return Vec::new();
    }
    let factorium = tree.read("factorium.toml");
    let gate = factorium.as_deref().map(gate).unwrap_or_default();
    let slow = gate.slow.as_deref().map(script);
    let stage = slow.clone().unwrap_or_else(|| String::from("gate.sh"));
    let named = models.join("`, `");
    let mut drifts = Vec::new();
    if !tree.read(&stage).as_deref().is_some_and(runs_model) {
        let (finding, fix) = match slow {
            Some(_) => (
                format!(
                    "truefit.toml declares the model `{named}`, and {stage}, the promotion stage `[gate] slow` names, runs no `truefit model`"
                ),
                format!(
                    "run `truefit model` in {stage}, not in gate.sh, as `agent-cli help gate` says"
                ),
            ),
            None => (
                format!(
                    "truefit.toml declares the model `{named}`, and gate.sh runs no `truefit model`, nor does factorium.toml name a `[gate] slow` that does"
                ),
                String::from(
                    "run `truefit model` in gate.sh, or in the script a `[gate] slow` names where the host has a promotion stage, as `agent-cli help gate` says",
                ),
            ),
        };
        drifts.push(Drift::new(Rule::Model, finding, fix, &[stage.as_str()]));
    }
    if factorium.is_some() && !gate.regenerated.contains(RECORD) {
        drifts.push(Drift::new(
            Rule::Model,
            format!(
                "truefit.toml declares the model `{named}`, and factorium.toml's `[gate] regenerated` lists no `{RECORD}`"
            ),
            format!(
                "add \"{RECORD}\" to `[gate] regenerated` in factorium.toml, as `agent-cli help gate` says"
            ),
            &["factorium.toml"],
        ));
    }
    drifts
}

/// The name of each `[[model]]` of `truefit` (`<unnamed>` for one with
/// none), in order.
fn models(truefit: &str) -> Vec<String> {
    let mut models: Vec<String> = Vec::new();
    let mut in_model = false;
    for line in truefit.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_model = line == "[[model]]";
            if in_model {
                models.push(String::from("<unnamed>"));
            }
            continue;
        }
        if in_model
            && let Some(value) = value(line, "name")
            && let Some(last) = models.last_mut()
        {
            *last = String::from(value.trim_matches('"'));
        }
    }
    models
}

/// What `factorium.toml`'s `[gate]` says of the model.
#[derive(Default)]
struct Gate {
    /// The command `slow` names.
    slow: Option<String>,
    /// The text of `regenerated`'s list, across its lines.
    regenerated: String,
}

/// `factorium`'s `[gate]`.
fn gate(factorium: &str) -> Gate {
    let mut gate = Gate::default();
    let mut in_gate = false;
    // Within `regenerated`'s list, until the line that closes it.
    let mut listing = false;
    for line in factorium.lines() {
        let line = line.trim();
        if listing {
            gate.regenerated.push_str(line);
            listing = !line.contains(']');
            continue;
        }
        if line.starts_with('[') {
            in_gate = line == "[gate]";
            continue;
        }
        if !in_gate {
            continue;
        }
        if let Some(slow) = value(line, "slow") {
            gate.slow = Some(String::from(slow.trim_matches('"')));
        } else if let Some(list) = value(line, "regenerated") {
            gate.regenerated.push_str(list);
            listing = !list.contains(']');
        }
    }
    gate
}

/// The value of `line` when it sets `key`.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (named, value) = line.split_once('=')?;
    (named.trim() == key).then_some(value.trim())
}

/// The script the command `slow` runs, as a path in the repository: its
/// first word ending in `.sh`, else its first word.
fn script(slow: &str) -> String {
    let mut words = slow.split_whitespace();
    let first = words.clone().next().unwrap_or(slow);
    let word = words.find(|word| word.ends_with(".sh")).unwrap_or(first);
    String::from(word.strip_prefix("./").unwrap_or(word))
}

/// Whether `script` runs `truefit model` on a line that is no comment.
fn runs_model(script: &str) -> bool {
    script.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#') && line.contains("truefit model")
    })
}

#[cfg(test)]
mod tests {
    use super::drifts;
    use crate::{File, Written};

    fn found(files: &[(&str, &str)]) -> Vec<(String, String, String)> {
        let files: Vec<File> = files
            .iter()
            .map(|(path, contents)| File {
                path: String::from(*path),
                contents: String::from(*contents),
                executable: false,
                seed: false,
            })
            .collect();
        drifts(&Written(&files))
            .into_iter()
            .map(|drift| (drift.finding, drift.fix, drift.files.join(",")))
            .collect()
    }

    const MODELS: &str = "[promises]\nsources = []\n\n[[model]]\nname = \"blobs\"\nspec = \"models/Blobs.tla\"\n\n[[model]]\nname = \"delivery\"\n";

    #[test]
    fn a_declared_model_no_stage_runs_is_drift_naming_the_stage_s_script() {
        // lightbox at 3414dfe: two models, gate.sh running `truefit
        // contract` only, no `[gate] slow`, the record not regenerated.
        let factorium =
            "[gate]\nfast = \"./gate.sh\"\nregenerated = [\".slimfit/baseline.json\"]\n";
        let gate = "#!/bin/sh\ntruefit contract\n# truefit model is slow\n";
        let drifts = found(&[
            ("truefit.toml", MODELS),
            ("gate.sh", gate),
            ("factorium.toml", factorium),
        ]);
        assert_eq!(drifts.len(), 2, "{drifts:?}");
        assert_eq!(
            drifts[0].0,
            "truefit.toml declares the model `blobs`, `delivery`, and gate.sh runs no `truefit model`, nor does factorium.toml name a `[gate] slow` that does"
        );
        assert_eq!(drifts[0].2, "gate.sh");
        assert_eq!(
            drifts[1].0,
            "truefit.toml declares the model `blobs`, `delivery`, and factorium.toml's `[gate] regenerated` lists no `.truefit/models/*.json`"
        );
        assert_eq!(drifts[1].2, "factorium.toml");

        // With a promotion stage, its script is where the model runs.
        let slow = "[gate]\nfast = \"./gate.sh\"\nslow = \"./slow.sh\"\nregenerated = [\n  \".slimfit/baseline.json\",\n  \".truefit/models/*.json\",\n]\n";
        let drifts = found(&[
            ("truefit.toml", MODELS),
            ("gate.sh", "truefit model\n"),
            ("slow.sh", "cargo build --release\n"),
            ("factorium.toml", slow),
        ]);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert!(drifts[0].0.contains("slow.sh, the promotion stage"));
        assert!(drifts[0].1.contains("not in gate.sh"));
        assert_eq!(drifts[0].2, "slow.sh");
    }

    #[test]
    fn a_model_run_in_its_stage_and_regenerated_is_no_drift() {
        // lightbox at its next landing: slow.sh runs it, the glob listed.
        let slow = "[gate]\nfast = \"./gate.sh\"\nslow = \"./slow.sh\"\nregenerated = [\".slimfit/baseline.json\", \".truefit/models/*.json\"]\n";
        let files = [
            ("truefit.toml", MODELS),
            ("gate.sh", "truefit contract\n"),
            ("slow.sh", "truefit model >/dev/null\n"),
            ("factorium.toml", slow),
        ];
        assert_eq!(found(&files), []);
        // No `[gate] slow`: gate.sh runs it, as agent-cli's own does.
        let fast = "[gate]\nfast = \"./gate.sh\"\nregenerated = [\".truefit/models/*.json\"]\n";
        let files = [
            ("truefit.toml", MODELS),
            ("gate.sh", "truefit model\n"),
            ("factorium.toml", fast),
        ];
        assert_eq!(found(&files), []);
        // No factorium.toml: gate.sh is the stage, no regenerated asked.
        let files = [("truefit.toml", MODELS), ("gate.sh", "truefit model\n")];
        assert_eq!(found(&files), []);
        // No model declared: nothing asked.
        let files = [
            ("truefit.toml", "[promises]\n"),
            ("gate.sh", "truefit contract\n"),
        ];
        assert_eq!(found(&files), []);
    }

    #[test]
    fn doctor_answers_the_drift_and_next_a_task_with_its_steps() {
        use crate::{Lacking, Pins, drift};
        let files: Vec<File> = [
            ("truefit.toml", MODELS),
            ("gate.sh", "slimfit check\ntruefit contract\ndocfit check\n"),
        ]
        .iter()
        .map(|(path, contents)| File {
            path: String::from(*path),
            contents: String::from(*contents),
            executable: false,
            seed: false,
        })
        .collect();
        let drifts = drift::doctor(&Written(&files), &Pins::current(), &Lacking);
        let model: Vec<_> = drifts
            .iter()
            .filter(|drift| drift.rule == drift::Rule::Model)
            .cloned()
            .collect();
        assert_eq!(model.len(), 1, "{drifts:?}");
        let tasks = drift::tasks(&model);
        assert_eq!(tasks[0].kind, "drift-model");
        assert_eq!(tasks[0].files, ["gate.sh"]);
        assert!(
            tasks[0].steps.starts_with("run `truefit model` in gate.sh"),
            "{}",
            tasks[0].steps
        );
    }
}
