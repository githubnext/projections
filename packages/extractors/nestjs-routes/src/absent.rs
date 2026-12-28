//! What must run without Node: the built-in's inputs, checked as its TypeScript library checks them, so an invalid one
//! fails the same way; and the extraction of a revision without TypeScript source to discover, which is absent, as the
//! library's is. Both are pinned to the same goldens as the library (`tests/fixtures/goldens`).

use crate::sources::{DISCOVERED, discovered, ignored, test_file, unsupported};
use anyhow::Result;
use projections_extractor_sdk::{Context, Diagnostic, extraction, fail, strings, text};
use serde_json::{Value, json};

/// What the library always leaves out, listed in `metadata.limitations`: its `LIMITATIONS`.
const LIMITATIONS: [&str; 9] = [
    "The routes the controllers' decorators declare, read statically: a controller's or handler's path built from string enum members, const strings and template literals of them is read through the repository's own modules (relative imports, re-exports and the nearest tsconfig.json's paths and baseUrl), to a bounded depth.",
    "Any other computed path (an object's property, a concatenation, a call, a package's export) and a version or option given as a constant aren't evaluated: a handler whose path depends on one is listed as unresolved, with its method, the rest of its path and its guards.",
    "Every route of an application whose global prefix, versioning or RouterModule paths the source doesn't show (a computed argument, calls that disagree, a call outside every application's directory) is unresolved, never given NestJS's default; inputs.globalPrefix supplies a prefix.",
    "A controller is a class decorated with @Controller imported from @nestjs/common, with the handlers of the classes it extends, found by name among the files read (a base class elsewhere, or a mixin, is a warning); a handler a nearer class overrides without a decorator is unresolved.",
    "Every controller read is listed, whether or not a module the application boots imports it; RouterModule.register paths apply to the controllers of the modules they name, matched by class name.",
    "Each application is a file that calls NestFactory.create; the setGlobalPrefix and enableVersioning calls in its directory configure its controllers' routes, except one inside an implementation of the same method on its own object, as NestJS's own forwards it. A global prefix's exclusions match `:param` segments and a trailing wildcard, as path-to-regexp does, and no other patterns.",
    "Controllers are read from TypeScript (.ts, .mts, .cts); one in .tsx or JavaScript is a warning, not read. A file nesting brackets or template literals deeper than 256 is skipped, with a warning.",
    "Routes added outside controllers (middleware, the HTTP adapter's own routes, a document @nestjs/swagger serves) and GraphQL resolvers, microservice message patterns and WebSocket gateways aren't listed.",
    "Routes are listed by path, not in the order NestJS registers them; of several request method decorators on one method, the first (outermost) is read, as NestJS applies it last.",
];

/// The failure of an `inputs.sources` that isn't a list of files, folders and globs, for `error`.
fn invalid_sources(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.sources isn't a list of sources: name each file, folder or glob, relative to the project",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// Fails as the library's `options` does on an invalid input: the sources, then the global prefix.
pub(crate) fn check_inputs(inputs: &Value) -> Result<()> {
    let sources = match inputs.get("sources") {
        None => None,
        Some(Value::String(selection)) => Some(vec![selection.clone()]),
        Some(value) => Some(strings(value, "inputs.sources").map_err(|error| invalid_sources(&error))?),
    };
    for source in sources.iter().flatten() {
        text(&json!(source), "inputs.sources").map_err(|error| invalid_sources(&error))?;
    }
    if sources.as_ref().is_some_and(Vec::is_empty) {
        return Err(fail(
            "inputs.sources names nothing: name at least one file, folder or glob, or leave it out to find the controllers",
            Some(Diagnostic::new("inputs.sources must name at least one file, folder or glob")),
        ));
    }
    if !matches!(inputs.get("globalPrefix"), None | Some(Value::Null | Value::String(_))) {
        return Err(fail(
            "inputs.globalPrefix isn't a string: set it to the prefix every route has, or leave it out to read it from the code",
            Some(Diagnostic::new("inputs.globalPrefix must be a string")),
        ));
    }
    Ok(())
}

/// The extraction of a revision that discovery finds nothing to read in (no TypeScript source, and no controller in a
/// language the library doesn't read, which it would warn about): absent, as the library's is, with nothing it needs
/// Node to read. `None` for any other revision, or a definition that selects its sources.
pub(crate) fn without_source(cx: &Context) -> Result<Option<Value>> {
    if cx.definition()["inputs"].get("sources").is_some() {
        return Ok(None);
    }
    let files = cx.files()?;
    let readable = |file: &&String| discovered(file) || (unsupported(file) && !test_file(file) && !ignored(file));
    if files.iter().any(|file| readable(&file)) {
        return Ok(None);
    }
    // Discovered, the subject is the files that declare a controller: none here.
    cx.subject_matches_any(&DISCOVERED, &[])?;
    let application = json!({"root": "", "bootstraps": [], "globalPrefix": null, "versioning": null, "modulePaths": null});
    let metadata = json!({
        "framework": "nestjs",
        "authority": "NestJS controllers' decorators, read statically by Projections",
        "applications": [application],
        "controllers": [],
        "unresolved": 0,
        "limitations": LIMITATIONS,
    });
    Ok(Some(extraction("api/v0", vec![], vec![], Some(metadata))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use projections_extractor_sdk::testing;
    use std::path::Path;

    fn goldens() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/goldens")
    }

    #[test]
    fn a_revision_without_typescript_source_is_absent_as_the_library_writes_it() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("README.md"), "No application yet\n").unwrap();
        let files = projections_extractor_sdk::repository_files(root.path()).unwrap();
        let cx = testing::context(root.path(), json!({"id": "routes", "extractor": "nestjs-routes", "inputs": {}})).with_files(files);
        let extraction = testing::extract(&cx, |cx| Ok(without_source(cx)?.unwrap())).unwrap();
        let golden: Value = serde_json::from_str(&std::fs::read_to_string(goldens().join("absent.json")).unwrap()).unwrap();
        assert_eq!(extraction, golden);
        // A controller in a language the library doesn't read is warned about, so the library reads that revision.
        std::fs::write(root.path().join("page.controller.tsx"), "").unwrap();
        let files = projections_extractor_sdk::repository_files(root.path()).unwrap();
        let cx = testing::context(root.path(), json!({"id": "routes", "extractor": "nestjs-routes", "inputs": {}})).with_files(files);
        assert!(without_source(&cx).unwrap().is_none());
    }

    #[test]
    fn invalid_inputs_fail_as_the_library_fails_them() {
        for (inputs, golden) in [
            (json!({"globalPrefix": 7}), "prefix-not-text.txt"),
            (json!({"sources": []}), "selected-none.txt"),
        ] {
            let error = check_inputs(&inputs).unwrap_err();
            let pinned = std::fs::read_to_string(goldens().join(golden)).unwrap();
            assert_eq!(format!("{error:#}\n"), pinned, "{inputs}");
        }
        for inputs in [json!({"sources": ""}), json!({"sources": [" "]}), json!({"sources": ["src", 7]}), json!({"sources": {}})] {
            let failed = projections_extractor_sdk::Failed::summarized(
                &check_inputs(&inputs).unwrap_err(),
                projections_extractor_sdk::Summaries::Sdk,
            );
            assert!(failed.summary.starts_with("inputs.sources isn't a list of sources"), "{inputs}");
        }
        assert!(check_inputs(&json!({"sources": "src", "globalPrefix": null})).is_ok());
    }
}
