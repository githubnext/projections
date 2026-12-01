//! The renderer checks step: the projection's scenarios rendered in a
//! headless browser, and the image `--png` writes.

use super::{
    failed,
    projection::{Checker, Rendered},
    scenarios::write_scenarios,
    stage::{Scenarios, renderer_checks},
    step,
};
use crate::{assets, browser, fixtures, runtime::DefinitionSource, snapshot};
use anyhow::Result;
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::Path};

impl Checker<'_> {
    /// Runs the renderer checks on the projection's scenarios, then writes `--png`.
    pub(super) async fn render(&self, target: Rendered<'_>, executable: &Path, steps: &mut Vec<Value>) -> Result<()> {
        let directory = tempfile::Builder::new().prefix("projections-check-").tempdir()?;
        let path = match target.document {
            Some(document) => Some(write_scenarios(
                directory.path(),
                &self.root,
                target.definition,
                target.definition["title"].as_str().unwrap_or(target.id),
                target.renderer_name()?,
                document,
                target.comparison,
            )?),
            None => None,
        };
        let sources = target.sources(&self.root, path);
        if sources.is_empty() {
            steps.push(step(
                "render",
                "Renderer checks",
                "fail",
                "The renderer package has no scenarios.json for --scenario to name",
            ));
            return Ok(());
        }
        let loaded = fixtures::load(&sources, target.bundle.as_slice(), "", true, self.runner.trust);
        for error in loaded.errors() {
            steps.push(step("render", "Renderer scenarios", "fail", error));
        }
        let (mut keys, titles, ids) = scenario_keys(&loaded.value, self.options.from.is_some());
        if !self.options.scenarios.is_empty() {
            let missing: Vec<&String> = self
                .options
                .scenarios
                .iter()
                .filter(|id| !ids.values().any(|known| known == *id))
                .collect();
            if !missing.is_empty() {
                let mut known: Vec<&str> = ids.values().map(String::as_str).collect();
                known.sort_unstable();
                known.dedup();
                steps.push(step(
                    "render",
                    "Renderer checks",
                    "fail",
                    format!(
                        "No scenario {}: the scenarios are {}",
                        missing.iter().map(|id| id.as_str()).collect::<Vec<_>>().join(", "),
                        known.join(", ")
                    ),
                ));
            }
            keys.retain(|key| ids.get(key).is_some_and(|id| self.options.scenarios.contains(id)));
        }
        let rerun = Rerun {
            projection: target.id,
            trust: self.runner.trust,
            ids: &ids,
        };
        match renderer_checks(
            Scenarios {
                sources: &sources,
                bundle: target.bundle,
                trust: self.runner.trust,
                keys: &keys,
                checks: &self.options.only,
            },
            executable,
            &self.browsers,
            self.options.timeout,
            self.options.cancel.clone(),
        )
        .await
        {
            Ok(results) => steps.extend(results.into_iter().map(|(key, checks)| checks_step(&titles, &rerun, &key, checks))),
            Err(error) => steps.push(failed("render", "Renderer checks", &error)),
        }
        match target.document {
            Some(document) => self.png(document, executable, steps).await,
            None => Ok(()),
        }
    }

    /// `--png`: an image of the working tree's extraction, never overwriting a file.
    async fn png(&self, document: &Value, executable: &Path, steps: &mut Vec<Value>) -> Result<()> {
        let Some(png) = &self.options.png else {
            return Ok(());
        };
        if fs::symlink_metadata(png).is_ok() {
            steps.push(step(
                "png",
                "Image",
                "fail",
                format!("{} already exists; images never overwrite files, so name a new one", png.display()),
            ));
            return Ok(());
        }
        let rendered = snapshot::render_with(
            snapshot::Request {
                document: document.clone(),
                definition_revision: Some("working-tree".into()),
                repo: self.root.clone(),
                trust: self.runner.trust,
                definition: DefinitionSource::Base,
                assets: assets::inspector_assets()?.path.clone(),
                mode: None,
                progress: None,
                focus: snapshot::Focus::default(),
                theme: snapshot::Theme::Light,
                frame: snapshot::Frame::Card,
                matte: None,
                width: 1280,
                height: 800,
                scale: 1.0,
                browser: executable.to_path_buf(),
                transport: browser::Transport::default(),
                timeout: self.options.timeout,
                cancel: self.options.cancel.clone(),
            },
            &self.browsers,
        )
        .await;
        match rendered.and_then(|rendered| crate::create_file(png, &rendered.png)) {
            Ok(()) => steps.push(step("png", "Image", "pass", format!("Wrote {}", png.display()))),
            Err(error) => steps.push(failed("png", "Image", &error)),
        }
        Ok(())
    }
}

/// The keys of the loaded scenarios that can be checked, and each one's title and the ID `--scenario` names it by.
fn scenario_keys(loaded: &Value, supplied: bool) -> (Vec<String>, HashMap<String, String>, HashMap<String, String>) {
    let mut titles = HashMap::new();
    let mut ids = HashMap::new();
    let keys = loaded["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|scenario| scenario["error"].is_null())
        .filter_map(|scenario| {
            let key = scenario["key"].as_str()?.to_owned();
            titles.insert(key.clone(), scenario_title(scenario, supplied));
            ids.insert(key.clone(), scenario["id"].as_str().unwrap_or_default().to_owned());
            Some(key)
        })
        .collect();
    (keys, titles, ids)
}

fn scenario_title(scenario: &Value, supplied: bool) -> String {
    if scenario["source"] != "check" {
        format!("scenarios.json {}", scenario["id"].as_str().unwrap_or_default())
    } else if scenario["id"] == "head" {
        "HEAD → working tree".to_owned()
    } else if supplied {
        "supplied extraction".to_owned()
    } else {
        "working tree".to_owned()
    }
}

/// What a failed scenario's rerun command needs: the projection, whether it ran with trust and each key's scenario ID.
struct Rerun<'a> {
    projection: &'a str,
    trust: bool,
    ids: &'a HashMap<String, String>,
}

impl Rerun<'_> {
    /// The command that checks just these failed checks on just this scenario.
    fn command(&self, key: &str, failed: &[&str]) -> String {
        let mut command = format!("projections check -p {}", self.projection);
        if let Some(id) = self.ids.get(key) {
            command.push_str(&format!(" --scenario {id}"));
        }
        for check in failed {
            command.push_str(&format!(" --only {check}"));
        }
        if self.trust {
            command.push_str(" --trust");
        }
        command
    }
}

/// One scenario's renderer checks as a step, its failures as details and the command that reruns just them.
fn checks_step(titles: &HashMap<String, String>, rerun: &Rerun<'_>, key: &str, checks: Value) -> Value {
    let all = checks.as_array().cloned().unwrap_or_default();
    let failures: Vec<String> = all
        .iter()
        .filter(|check| check["status"] == "fail")
        .flat_map(|check| {
            let title = check["title"].as_str().unwrap_or_default().to_owned();
            check["details"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(move |detail| format!("{title}: {}", detail.as_str().unwrap_or_default()))
        })
        .collect();
    let passed = all.iter().filter(|check| check["status"] == "pass").count();
    let skipped = all.iter().filter(|check| check["status"] == "skip").count();
    let scenario = titles.get(key).map_or("working tree", String::as_str);
    let mut value = step(
        "render",
        &format!("Renderer checks, {scenario}"),
        if failures.is_empty() { "pass" } else { "fail" },
        format!("{passed} passed, {} failed, {skipped} skipped", all.len() - passed - skipped),
    );
    if !failures.is_empty() {
        value["details"] = json!(failures);
        let failed: Vec<&str> = all
            .iter()
            .filter(|check| check["status"] == "fail")
            .filter_map(|check| check["id"].as_str())
            .collect();
        value["rerun"] = json!(rerun.command(key, &failed));
    }
    value["checks"] = Value::Array(all);
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_scenario_says_how_to_rerun_just_its_failed_checks() {
        let ids = HashMap::from([("check/head".to_owned(), "head".to_owned())]);
        let rerun = Rerun {
            projection: "access-map",
            trust: true,
            ids: &ids,
        };
        let checks = json!([
            {"id": "opens-fitted", "title": "Opens fitted", "status": "fail", "details": ["cut"]},
            {"id": "palette", "title": "Colors", "status": "pass", "details": []},
            {"id": "spacing", "title": "Spacing", "status": "fail", "details": ["off"]},
        ]);
        let step = checks_step(&HashMap::new(), &rerun, "check/head", checks);
        assert_eq!(
            step["rerun"],
            "projections check -p access-map --scenario head --only opens-fitted --only spacing --trust"
        );
        let passed = checks_step(&HashMap::new(), &rerun, "check/head", json!([{"id": "palette", "status": "pass"}]));
        assert!(passed.get("rerun").is_none());
    }
}
