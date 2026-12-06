//! Runs the Node extractor helper this package builds, for the built-in
//! TypeScript compiler extractors (`typescript-public-api` and `nestjs-di`).

use anyhow::{Result, anyhow, ensure};
use projections_extractor_sdk::{Context, Failure, MAX_REQUEST_BYTES, execute_reporting, parse_json};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// How to install the Node.js the TypeScript compiler extractors run: the project's own.
pub const INSTALL_NODE: &str = "install Node.js 20 or newer (https://nodejs.org/en/download), as the project's own build does";

/// Runs the Node helper shipped with Projections for the TypeScript compiler
/// extractors.
///
/// These extractors examine Node projects, so they use the project's own Node.js
/// (`node` on PATH) and its own installed `typescript` package, resolved
/// from the repository checkout. The helper itself is one self-contained file that
/// needs nothing else; Projections never installs packages.
pub fn node_helper(cx: &Context) -> Result<Value> {
    node_helper_with(cx, cx.request())
}

/// [`node_helper`] with `request` in place of the context's own, for example one
/// whose declared inputs leave out what the revision lacks ([`present_inputs`]).
pub fn node_helper_with(cx: &Context, request: &Value) -> Result<Value> {
    let id = cx.extractor().to_owned();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let helper = cx.helper("helpers/node/extractor.mjs", source)?;
    ensure!(
        helper.is_file(),
        "{id} requires the Node extractor helper shipped with Projections ({}); this distribution is incomplete. \
         In a source checkout, build it with `npm run build --workspace @githubnext/projections-typescript-support`",
        helper.display()
    );
    let path = cx.environment(&[]).get("PATH").cloned().unwrap_or_default();
    ensure!(
        std::env::split_paths(&path).any(|directory| ["node", "node.exe"].iter().any(|name| directory.join(name).is_file())),
        "{id} examines a Node project with the repository's own Node.js 20 or newer, \
         which was not found on PATH. Install Node.js as the project's own build does"
    );
    let checkout = cx.checkout()?;
    let request = serde_json::to_string(request)?;
    ensure!(request.len() <= MAX_REQUEST_BYTES, "Extractor request exceeds 2 MiB");
    let argv = vec![
        "node".into(),
        helper.to_string_lossy().into_owned(),
        id,
        checkout.to_string_lossy().into_owned(),
    ];
    let output = execute_reporting(cx, cx.root(), argv, Some(&request), BTreeMap::new(), false).map_err(out_of_memory)?;
    parse_json(&output)
}

/// Node stops a helper that runs out of heap with an abort and a garbage collector trace, which reads like a crash: the
/// error says it ran out of memory instead, and what makes the program smaller or gives Node more.
fn out_of_memory(error: anyhow::Error) -> anyhow::Error {
    let heap = error.chain().filter_map(|cause| cause.downcast_ref::<Failure>()).any(|failure| {
        let stderr = String::from_utf8_lossy(&failure.stderr);
        stderr.contains("JavaScript heap out of memory") || stderr.contains("Reached heap limit")
    });
    if !heap {
        return error;
    }
    anyhow!(
        "The TypeScript program ran out of memory: Node.js reached its heap limit loading and checking it. \
         Select a tsconfig that includes only this package's sources (inputs.tsconfig), or name its entry points \
         (inputs.entrypoints) so the program holds only what they import. Or give Node more memory: set NODE_OPTIONS \
         to --max-old-space-size=<MiB> and list NODE_OPTIONS in the definition's execution.environment"
    )
}

/// The request with only the declared `tsconfig`, `tsconfigs` and `entrypoints`
/// the examined revision has, or `None` when it has none of them (the project
/// predates them). They are the anchors of its subject ([`Context::subject_exists`],
/// and [`Context::subject_found`] for an entry point pattern); each one it lacks is
/// recorded as a missing input: a path it doesn't have, or an entry point pattern
/// (`src/*.ts`) that matches none of its files.
pub fn present_inputs(cx: &Context) -> Result<Option<Value>> {
    let mut request = cx.request().clone();
    // A definition without inputs (one `explore` proposes) has none to leave out; indexing would add `inputs: null`.
    let Some(inputs) = request["projection"]["definition"]
        .get_mut("inputs")
        .filter(|inputs| inputs.is_object())
    else {
        return Ok(Some(request));
    };
    let (mut declared, mut present) = (0, 0);
    let mut keep = |cx: &Context, value: &Value| -> Result<bool> {
        let Some(path) = value.as_str() else {
            return Ok(true);
        };
        declared += 1;
        let exists = if path.contains('*') {
            pattern_exists(cx, path)?
        } else {
            cx.subject_exists(path)?
        };
        present += usize::from(exists);
        Ok(exists)
    };
    if let Some(tsconfig) = inputs.get("tsconfig").cloned()
        && !keep(cx, &tsconfig)?
    {
        inputs.as_object_mut().map(|inputs| inputs.remove("tsconfig"));
    }
    for name in ["tsconfigs", "entrypoints"] {
        match inputs.get_mut(name) {
            Some(Value::Array(items)) => {
                let mut kept = vec![];
                for mut item in items.drain(..) {
                    // A package's subpath map, among several packages' entry points: its own entries that are present.
                    if let Value::Object(entries) = &mut item {
                        let mut present = serde_json::Map::new();
                        for (key, value) in std::mem::take(entries) {
                            if keep(cx, &value)? {
                                present.insert(key, value);
                            }
                        }
                        *entries = present;
                        if !entries.is_empty() {
                            kept.push(item);
                        }
                    } else if keep(cx, &item)? {
                        kept.push(item);
                    }
                }
                *items = kept;
            }
            Some(Value::Object(entries)) => {
                let mut kept = serde_json::Map::new();
                for (key, value) in std::mem::take(entries) {
                    if keep(cx, &value)? {
                        kept.insert(key, value);
                    }
                }
                *entries = kept;
            }
            _ => {}
        }
        if inputs
            .get(name)
            .is_some_and(|value| value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(serde_json::Map::is_empty))
        {
            inputs.as_object_mut().map(|inputs| inputs.remove(name));
        }
    }
    Ok((declared == 0 || present > 0).then_some(request))
}

/// Whether an entry point pattern (`src/*.ts`) matches one of the revision's files, recording it as an anchor of the
/// subject, and as a missing input when it matches none. It is normalized as a path is (`./src/./*.ts` is `src/*.ts`, and `..` reaches a sibling
/// project), as the extractor resolves it.
fn pattern_exists(cx: &Context, pattern: &str) -> Result<bool> {
    let normalized = cx.repository_path(pattern)?;
    // The directory it names before its first `*` must be in a declared scope, or hold some of it: a pattern that can
    // reach nothing the extractor may examine is an error, as a path outside it is, not absence.
    if let Some(scope) = cx.scope() {
        let fixed = &normalized[..normalized.find('*').unwrap_or(normalized.len())];
        let directory = fixed.rsplit_once('/').map_or("", |(directory, _)| directory);
        let under = |path: &str, parent: &str| parent.is_empty() || path == parent || path.starts_with(&format!("{parent}/"));
        ensure!(
            scope.iter().any(|item| under(directory, item) || under(item, directory)),
            "{} read {normalized}, outside its declared scope ({}); declare it in the definition's scope",
            cx.extractor(),
            scope.join(", ")
        );
    }
    let exists = cx.repository_files()?.iter().any(|file| pattern_matches(&normalized, file));
    // Matched with Node's subpath patterns rather than the SDK's glob grammar (subject_matches), so anchored directly.
    cx.subject_found(pattern, exists);
    Ok(exists)
}

/// Whether `file` matches `pattern` as Node's subpath patterns match: every `*` stands for the same text, which may
/// span directories.
fn pattern_matches(pattern: &str, file: &str) -> bool {
    let pieces: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
        return false;
    };
    let fixed: usize = pieces.iter().map(|piece| piece.len()).sum();
    if pieces.len() < 2 || file.len() <= fixed || !file.starts_with(first) || !file.ends_with(last) {
        return false;
    }
    let extra = file.len() - fixed;
    extra % (pieces.len() - 1) == 0
        && file
            .get(first.len()..first.len() + extra / (pieces.len() - 1))
            .is_some_and(|star| pieces.join(star) == file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_helper_out_of_heap_says_it_ran_out_of_memory() {
        let failure = |stderr: &str| {
            anyhow::Error::from(Failure {
                message: "node exited with signal: 6 (SIGABRT)".into(),
                stdout: Vec::new(),
                stderr: stderr.as_bytes().to_vec(),
            })
        };
        let trace = "<--- Last few GCs --->\n[1:0x1]    25000 ms: Mark-Compact 4000.1 (4100.0) -> 3990.2 (4101.0) MB\n\nFATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory\n";
        let message = format!("{:#}", out_of_memory(failure(trace)));
        assert!(message.starts_with("The TypeScript program ran out of memory"), "{message}");
        assert!(
            message.contains("--max-old-space-size") && !message.contains("Mark-Compact"),
            "{message}"
        );
        let other = format!("{:#}", out_of_memory(failure("TypeScript analysis failed")));
        assert!(other.contains("TypeScript analysis failed"), "{other}");
    }

    #[test]
    fn an_entry_point_pattern_is_present_when_it_matches_a_file() {
        let root = tempfile::tempdir().unwrap();
        for file in ["tsconfig.json", "src/index.ts", "src/button.ts", "src/deep/one.ts"] {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "export {};").unwrap();
        }
        let entrypoints = json!({".": "src/index.ts", "./*": "./src/./*.ts", "./components/*": "components/*.tsx"});
        let definition =
            json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"tsconfig": "tsconfig.json", "entrypoints": entrypoints}});
        let cx = projections_extractor_sdk::testing::context(root.path(), definition);
        let request = present_inputs(&cx).unwrap().unwrap();
        // A pattern that matches files is kept beside the fixed entry point; one that matches none is missing.
        assert_eq!(
            request["projection"]["definition"]["inputs"]["entrypoints"],
            json!({".": "src/index.ts", "./*": "./src/./*.ts"})
        );
        assert_eq!(cx.missing_inputs(), ["components/*.tsx"]);
        // Outside a declared scope, a pattern can't be examined: that's an error, as it is for a path.
        let mut request = projections_extractor_sdk::testing::request(
            root.path(),
            json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": {".": "src/index.ts", "./*": "other/*.ts"}}}),
            false,
        );
        request["repository"]["scope"] = json!(["src"]);
        std::fs::create_dir_all(root.path().join("other")).unwrap();
        std::fs::write(root.path().join("other/one.ts"), "export {};").unwrap();
        let scoped = Context::new("typescript-public-api", request.clone()).unwrap();
        let error = present_inputs(&scoped).unwrap_err();
        assert!(format!("{error:#}").contains("outside its declared scope"), "{error:#}");
        // A scope of files is one a pattern of their directory reaches.
        request["repository"]["scope"] = json!(["src/index.ts", "src/button.ts"]);
        request["projection"]["definition"]["inputs"]["entrypoints"] = json!({".": "src/index.ts", "./*": "src/*.ts"});
        let files = Context::new("typescript-public-api", request).unwrap();
        let kept = present_inputs(&files).unwrap().unwrap();
        assert_eq!(
            kept["projection"]["definition"]["inputs"]["entrypoints"],
            json!({".": "src/index.ts", "./*": "src/*.ts"})
        );
        assert!(pattern_matches("src/*/*.ts", "src/one/one.ts"));
        assert!(!pattern_matches("src/*/*.ts", "src/one/two.ts"));
        assert!(!pattern_matches("src/*.ts", "src/.ts"));
    }

    #[test]
    fn an_entry_point_pattern_anchors_the_subject() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("README.md"), "").unwrap();
        let definition = json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": {"./*": "src/*.ts"}}});
        let cx = projections_extractor_sdk::testing::context(root.path(), definition);
        assert!(present_inputs(&cx).unwrap().is_none());
        // A pattern that matches nothing is the only anchor checked, so the subject is absent, and missing once.
        let extraction = cx.finish(json!({"entities": [], "relationships": []})).unwrap();
        assert_eq!(extraction["presence"], "absent");
        assert_eq!(extraction["missingInputs"], json!(["src/*.ts"]));

        std::fs::create_dir_all(root.path().join("src/deep")).unwrap();
        std::fs::write(root.path().join("src/deep/one.ts"), "export {};").unwrap();
        let entrypoints = json!({".": "src/index.ts", "./*": "src/*.ts"});
        let definition = json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": entrypoints}});
        let cx = projections_extractor_sdk::testing::context(root.path(), definition);
        assert!(present_inputs(&cx).unwrap().is_some());
        // A pattern that matches (`*` spanning directories, as Node's does) keeps the subject present beside a missing path.
        let extraction = cx.finish(json!({"entities": [], "relationships": []})).unwrap();
        assert_eq!(extraction["presence"], "present");
        assert_eq!(extraction["missingInputs"], json!(["src/index.ts"]));
    }

    #[test]
    fn a_definition_without_inputs_keeps_none() {
        let root = std::env::temp_dir();
        let cx = projections_extractor_sdk::testing::context(&root, json!({"id": "api", "extractor": "typescript-public-api"}));
        let request = present_inputs(&cx).unwrap().unwrap();
        assert!(request["projection"]["definition"].get("inputs").is_none(), "{request}");
    }

    #[test]
    fn several_packages_entry_points_keep_those_the_revision_has() {
        let root = tempfile::tempdir().unwrap();
        for file in ["a/tsconfig.json", "a/src/index.ts", "b/src/index.ts"] {
            std::fs::create_dir_all(root.path().join(file).parent().unwrap()).unwrap();
            std::fs::write(root.path().join(file), "").unwrap();
        }
        let cx = projections_extractor_sdk::testing::context(
            root.path(),
            json!({"id": "api", "extractor": "typescript-public-api", "inputs": {
                "tsconfigs": ["a/tsconfig.json", "c/tsconfig.json"],
                "entrypoints": [{".": "a/src/index.ts", "./gone": "a/src/gone.ts"}, {".": "b/src/index.ts"}, {".": "c/src/index.ts"}],
            }}),
        );
        let request = present_inputs(&cx).unwrap().unwrap();
        // A package the revision lacks entirely drops out, and so does an entry point it lacks.
        assert_eq!(
            request["projection"]["definition"]["inputs"],
            json!({"tsconfigs": ["a/tsconfig.json"], "entrypoints": [{".": "a/src/index.ts"}, {".": "b/src/index.ts"}]})
        );
    }
}
