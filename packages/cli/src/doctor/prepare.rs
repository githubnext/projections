//! Which of the environment's prepare steps each projection runs before reading another revision.

use crate::environment::{Step, checkout_upstreams, reads_files, selected};
use serde_json::Value;

/// The prepare steps `definition` runs, given those the working tree's environment declares (`steps`): none when it
/// declares none, or the definition's extractor reads files without them. A custom extractor that runs them all is
/// told how to run fewer, since each revision then waits for every step and fails with any.
pub(super) fn item(definition: &Value, steps: &[Step]) -> Option<Value> {
    let named = definition["execution"]["prepare"].as_array().is_some_and(|ids| !ids.is_empty());
    if steps.is_empty() && !named {
        return None;
    }
    let builtin = definition["extractor"].as_str();
    if builtin.is_some_and(|id| crate::extractors::reads_files_only(id, &definition["inputs"])) {
        return None;
    }
    let title = "Prepare steps";
    // A command that only reads files runs none itself; the upstream built-ins it builds on that read a checkout run
    // the steps the definition selects.
    let upstream: Vec<&str> = checkout_upstreams(definition).into_iter().map(|(name, _)| name).collect();
    if reads_files(definition) && upstream.is_empty() {
        return Some(super::item(
            "pass",
            title,
            "None: its extractor only reads the revision's files (extractor.access: files)",
        ));
    }
    let for_upstream = reads_files(definition).then(|| format!(", for the upstream {} it builds on", upstream.join(", ")));
    let running = selected(&serde_json::json!({"execution": definition["execution"]}), steps);
    let names = |steps: &[&Step]| steps.iter().map(|step| step.id.as_str()).collect::<Vec<_>>().join(", ");
    let Some(chosen) = definition["execution"]["prepare"].as_array() else {
        let all = names(&running);
        return Some(match (builtin, &for_upstream) {
            (_, Some(upstream)) => super::item(
                "warn",
                title,
                format!("All of them ({all}){upstream}, which reads a checkout; name the steps it needs in execution.prepare"),
            ),
            (Some(_), None) => super::item(
                "pass",
                title,
                format!("All of them ({all}), before it reads another revision; execution.prepare names fewer"),
            ),
            (None, None) => super::item(
                "warn",
                title,
                format!(
                    "All of them ({all}), before it reads each other revision. If its extractor only reads the revision's files, declare extractor.access: files; otherwise name the steps it needs in execution.prepare"
                ),
            ),
        });
    };
    let unknown: Vec<&str> = chosen
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| !steps.iter().any(|step| step.id == *id))
        .collect();
    if !unknown.is_empty() {
        return Some(super::item(
            "warn",
            title,
            format!(
                "execution.prepare names {}, which the environment doesn't declare, so it doesn't run; {}",
                unknown.join(", "),
                if steps.is_empty() {
                    "it declares no prepare steps".to_owned()
                } else {
                    format!("it declares {}", names(&steps.iter().collect::<Vec<_>>()))
                }
            ),
        ));
    }
    Some(super::item(
        "pass",
        title,
        if running.is_empty() {
            "None, as execution.prepare says".to_owned()
        } else {
            format!("{}{}, as execution.prepare says", names(&running), for_upstream.unwrap_or_default())
        },
    ))
}

#[cfg(test)]
mod tests {
    use crate::environment::Step;
    use serde_json::json;

    #[test]
    fn each_projection_says_which_prepare_steps_it_runs() {
        let step = |id: &str| Step {
            id: id.to_owned(),
            run: vec!["pnpm".to_owned(), id.to_owned()],
            key: vec!["pnpm-lock.yaml".to_owned()],
            directory: String::new(),
            environment: Vec::new(),
            timeout_ms: 1,
        };
        let steps = [step("install"), step("build")];
        let said =
            |definition: serde_json::Value| super::item(&definition, &steps).map(|item| (item["status"].clone(), item["message"].clone()));
        let custom = json!({"extractor": {"command": ["node", "x.mjs"]}});
        assert_eq!(super::item(&custom, &[]), None);
        let (status, message) = said(custom).unwrap();
        assert_eq!(status, "warn");
        assert!(message.as_str().unwrap().contains("All of them (install, build)") && message.as_str().unwrap().contains("access: files"));
        assert_eq!(
            said(json!({"extractor": {"command": ["node", "x.mjs"], "access": "files"}}))
                .unwrap()
                .0,
            "pass"
        );
        assert_eq!(said(json!({"extractor": "github-actions-jobs"})), None);
        assert_eq!(said(json!({"extractor": "typescript-public-api"})).unwrap().0, "pass");
        let (status, message) = said(json!({"extractor": {"command": ["node", "x.mjs"]}, "execution": {"prepare": ["build"]}})).unwrap();
        assert_eq!((status, message), (json!("pass"), json!("build, as execution.prepare says")));
        let (status, message) = said(json!({"extractor": "typescript-public-api", "execution": {"prepare": ["instal"]}})).unwrap();
        assert_eq!(status, "warn");
        assert!(
            message
                .as_str()
                .unwrap()
                .contains("names instal, which the environment doesn't declare")
        );
        assert_eq!(
            said(json!({"extractor": "typescript-public-api", "execution": {"prepare": []}}))
                .unwrap()
                .1,
            "None, as execution.prepare says"
        );
        // A command that only reads files, built on an upstream that reads a checkout: the upstream runs the steps.
        let upstream = json!({"extractor": {"command": ["node", "x.mjs"], "access": "files",
            "upstream": {"crates": {"extractor": "cargo-dependencies"}}}});
        let (status, message) = said(upstream.clone()).unwrap();
        assert_eq!(status, "warn");
        assert!(
            message
                .as_str()
                .unwrap()
                .contains("All of them (install, build), for the upstream crates"),
            "{message}"
        );
        let mut chosen = upstream;
        chosen["execution"] = json!({"prepare": ["install"]});
        assert_eq!(
            said(chosen).unwrap().1,
            "install, for the upstream crates it builds on, as execution.prepare says"
        );
        // Without steps, a selection names steps that never run.
        let named = json!({"extractor": "typescript-public-api", "execution": {"prepare": ["build"]}});
        let found = super::item(&named, &[]).unwrap();
        assert_eq!(found["status"], "warn");
        assert!(
            found["message"].as_str().unwrap().contains("it declares no prepare steps"),
            "{found}"
        );
        let none = json!({"extractor": "typescript-public-api", "execution": {"prepare": []}});
        assert_eq!(super::item(&none, &[]), None);
    }
}
