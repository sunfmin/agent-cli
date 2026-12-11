//! The rule `model`: a model `truefit.toml` declares is checked by
//! `truefit model` in the stage `agent-cli help gate` names, and its record
//! is in `[gate] regenerated`.

use super::{Drift, Rule};
use crate::Tree;

/// The record `truefit model` rewrites on each run.
const RECORD: &str = ".truefit/models/*.json";

/// The drift `model` of `tree`, none when `truefit.toml` names no
/// `[[model]]`: one when the stage, the script `factorium.toml`'s `slow`
/// names (its first word ending in `.sh`), else `gate.sh`, runs no `truefit
/// model`; one when a `factorium.toml` has no line listing [`RECORD`]. Each
/// line is read alone, comments aside, its key in any table.
pub fn drifts(tree: &impl Tree) -> Vec<Drift> {
    let truefit = tree.read("truefit.toml").unwrap_or_default();
    let mut models = Vec::new();
    let mut in_model = false;
    for line in code(&truefit) {
        if line.starts_with('[') {
            in_model = line == "[[model]]";
        } else if let Some(name) = value(line, "name").filter(|_| in_model) {
            models.push(name);
        }
    }
    if models.is_empty() {
        return Vec::new();
    }
    let named = format!("truefit.toml declares the model `{}`", models.join("`, `"));
    let factorium = tree.read("factorium.toml");
    let factorium = factorium.as_deref();
    let slow = factorium.and_then(|text| code(text).find_map(|line| value(line, "slow")));
    let stage = slow
        .and_then(|slow| slow.split_whitespace().find(|word| word.ends_with(".sh")))
        .map_or("gate.sh", |word| word.trim_start_matches("./"));
    let mut drifts = Vec::new();
    let runs = tree.read(stage).unwrap_or_default();
    if !code(&runs).any(|line| line.contains("truefit model")) {
        drifts.push(Drift::new(
            Rule::Model,
            format!("{named}, and {stage} runs no `truefit model`"),
            format!("run `truefit model` in {stage}: the script `[gate] slow` names where there is one, else gate.sh, as `agent-cli help gate` says"),
            &[stage],
        ));
    }
    if factorium.is_some_and(|text| !code(text).any(|line| line.contains(RECORD))) {
        drifts.push(Drift::new(
            Rule::Model,
            format!("{named}, and factorium.toml's `[gate] regenerated` lists no `{RECORD}`"),
            format!("add \"{RECORD}\" to `[gate] regenerated` in factorium.toml, as `agent-cli help gate` says"),
            &["factorium.toml"],
        ));
    }
    drifts
}

/// The lines of `text`, trimmed, that are no comment.
fn code(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
}

/// The string `line` sets `key` to, unquoted.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (named, value) = line.split_once('=')?;
    (named.trim() == key).then_some(value.trim().trim_matches('"'))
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
            "truefit.toml declares the model `blobs`, `delivery`, and gate.sh runs no `truefit model`"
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
        assert!(drifts[0].0.ends_with("and slow.sh runs no `truefit model`"));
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
