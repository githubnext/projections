//! A grouped extraction that runs out of heap, read again one package at a time.
//!
//! `projections explore` groups a monorepo's small packages into one definition (`inputs.tsconfigs`, with one subpath
//! map per package in `inputs.entrypoints` when any needs entry points), sized from the working tree, so that a
//! revision is one extraction rather than one per package. Grouping only saves work: a declaration's ID is its
//! package, subpath and name, so a grouped extraction is the union of the packages' own. An older revision may
//! still need far more memory for the same packages (its tsconfigs' `paths` reaching a large app, say); when the
//! group runs out of heap there, that revision alone is read one tsconfig at a time (the helper's `--only`) and the
//! results merged. The helper reads each with the group's request, so entry points belong to the tsconfigs they do in
//! the group and the compiler is the group's.

use crate::is_out_of_memory;
use anyhow::Result;
use projections_extractor_sdk::apart::{announce_part, retry_apart};
use projections_extractor_sdk::{Diagnostic, fail};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What a merged extraction says about how it was read.
const READ_APART: &str = "Its packages ran out of memory read together at this revision, so each was read alone and the results merged; declarations are the same either way.";

/// The extraction of `request`, run by `run` (all of it, or only one of its tsconfigs). A grouped request (two or more
/// tsconfigs) that runs out of heap fails asking the runner to run it again reading apart
/// ([`projections_extractor_sdk::apart`]), which gives that run a fresh timeout of the same size. Run so (`apart`), each
/// tsconfig is read alone, announced on stderr, and the extractions merged; one that runs out of heap alone fails,
/// naming it.
pub fn collect_grouped(request: &Value, apart: bool, mut run: impl FnMut(Option<&str>) -> Result<Value>) -> Result<Value> {
    let tsconfigs = grouped(request);
    let count = tsconfigs.len();
    if !apart || count < 2 {
        return run(None).map_err(|error| {
            if count < 2 || !is_out_of_memory(&error) {
                return error;
            }
            retry_apart(format!(
                "The TypeScript program ran out of memory reading its {count} packages together, so they are read again one at a time"
            ))
        });
    }
    let mut extractions = Vec::with_capacity(count);
    for (index, tsconfig) in tsconfigs.into_iter().enumerate() {
        announce_part(tsconfig, index + 1, count);
        let extraction = run(Some(tsconfig)).map_err(|error| {
            if is_out_of_memory(&error) {
                fail(
                    "The TypeScript program ran out of memory reading one package alone: name its entry points, or give Node more memory",
                    Some(
                        Diagnostic::new(format!(
                            "The TypeScript program ran out of memory: its {count} packages read together, and this one read alone. \
                             Name that package's entry points (inputs.entrypoints) so its program holds only what they import, \
                             or give Node more memory: set NODE_OPTIONS to --max-old-space-size=<MiB> and list NODE_OPTIONS in \
                             the definition's execution.environment"
                        ))
                        .at(tsconfig, None),
                    ),
                )
            } else {
                error.context(format!(
                    "{tsconfig}, read alone after its {count} packages ran out of memory together"
                ))
            }
        })?;
        extractions.push(extraction);
    }
    merge(extractions)
}

/// A grouped request's tsconfigs (`inputs.tsconfigs`), each of which the helper can read alone.
fn grouped(request: &Value) -> Vec<&str> {
    request["projection"]["definition"]["inputs"]["tsconfigs"]
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The packages' extractions as one: every entity and relationship once (packages read alone may each report one
/// they share, such as a declaration two re-export), in ID order, and the first's metadata with every package's
/// limitations, saying how it was read, and every package's warnings. Two that report the same ID differently, or two
/// packages of one name in different directories, fail, as they would read together: the group's checks span its
/// packages, so one read alone can't make them.
fn merge(extractions: Vec<Value>) -> Result<Value> {
    let mut merged = extractions.first().cloned().unwrap_or_else(|| json!({}));
    for collection in ["entities", "relationships"] {
        let mut items: BTreeMap<String, Value> = BTreeMap::new();
        for item in extractions
            .iter()
            .flat_map(|extraction| extraction[collection].as_array().cloned().unwrap_or_default())
        {
            let id = item["id"].as_str().unwrap_or_default().to_owned();
            match items.get(&id) {
                Some(known) if *known != item => {
                    return Err(fail(
                        "The packages, read alone after they ran out of memory together, disagree about an export: give each package its own definition",
                        Some(Diagnostic::new(format!(
                            "The TypeScript program ran out of memory read together, and its packages read alone disagree about {id}: \
                             read together, their exports would conflict. Give each package its own definition"
                        ))),
                    ));
                }
                Some(_) => {}
                None => {
                    items.insert(id, item);
                }
            }
        }
        merged[collection] = json!(items.into_values().collect::<Vec<_>>());
    }
    // Each package's name names one directory, as it must read together (`metadata.packages`, from the helper's `--only`).
    let mut directories: BTreeMap<String, Value> = BTreeMap::new();
    for package in extractions
        .iter()
        .flat_map(|extraction| extraction["metadata"]["packages"].as_array().cloned().unwrap_or_default())
    {
        let name = package["name"].as_str().unwrap_or_default().to_owned();
        match directories.get(&name) {
            Some(directory) if *directory != package["directory"] => {
                return Err(fail(
                    "The packages, read alone after they ran out of memory together, include two of one name: give each package its own definition",
                    Some(Diagnostic::new(format!(
                        "The TypeScript program ran out of memory read together, and its packages read alone include two named {name}: \
                         read together, package names must be unique. Give each package its own definition"
                    ))),
                ));
            }
            Some(_) => {}
            None => {
                directories.insert(name, package["directory"].clone());
            }
        }
    }
    if let Some(metadata) = merged["metadata"].as_object_mut() {
        metadata.remove("packages");
    }
    // Every package's warnings, each once.
    let mut warnings: Vec<Value> = Vec::new();
    for warning in extractions
        .iter()
        .flat_map(|extraction| extraction["warnings"].as_array().cloned().unwrap_or_default())
    {
        if !warnings.contains(&warning) {
            warnings.push(warning);
        }
    }
    if let Some(object) = merged.as_object_mut() {
        object.remove("warnings");
        if !warnings.is_empty() {
            object.insert("warnings".to_owned(), json!(warnings));
        }
    }
    let mut limitations: Vec<Value> = Vec::new();
    for limitation in extractions
        .iter()
        .flat_map(|extraction| extraction["metadata"]["limitations"].as_array().cloned().unwrap_or_default())
        .chain([json!(READ_APART)])
    {
        if !limitations.contains(&limitation) {
            limitations.push(limitation);
        }
    }
    merged["metadata"]["limitations"] = json!(limitations);
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OutOfMemory;
    use anyhow::anyhow;
    use projections_extractor_sdk::apart::asks_to_read_apart;
    use projections_extractor_sdk::{Failed, Summaries};
    use std::cell::RefCell;

    /// What the runner does: runs it, and runs it again reading apart when it asks to.
    fn collect(request: &Value, mut run: impl FnMut(Option<&str>) -> Result<Value>) -> Result<Value> {
        match collect_grouped(request, false, &mut run) {
            Err(error) if error.downcast_ref::<Failed>().is_some_and(asks_to_read_apart) => collect_grouped(request, true, run),
            other => other,
        }
    }

    fn request(inputs: Value) -> Value {
        json!({"projection": {"definition": {"id": "api", "extractor": "typescript-public-api", "inputs": inputs}}})
    }

    fn extraction(ids: &[&str], limitation: &str) -> Value {
        json!({
            "protocolVersion": 0,
            "schema": "api/v0",
            "entities": ids.iter().map(|id| json!({"id": id, "kind": "export"})).collect::<Vec<_>>(),
            "relationships": [],
            "metadata": {"ecosystem": "typescript", "limitations": [limitation]},
        })
    }

    #[test]
    fn a_group_out_of_memory_asks_the_runner_to_read_it_apart_with_a_fresh_budget() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let error = collect_grouped(&grouped, false, |_| Err(anyhow::Error::new(OutOfMemory))).unwrap_err();
        let failed = error.downcast_ref::<Failed>().unwrap();
        assert!(asks_to_read_apart(failed), "{error:#}");
        assert!(failed.summary.contains("reading its 2 packages together"), "{error:#}");
        // Run again reading apart, it never tries the group, which already ran out of memory.
        let runs = RefCell::new(Vec::new());
        collect_grouped(&grouped, true, |only| {
            runs.borrow_mut().push(only.map(str::to_owned));
            Ok(extraction(&[], "checker"))
        })
        .unwrap();
        assert_eq!(
            *runs.borrow(),
            [
                Some("packages/a/tsconfig.json".to_owned()),
                Some("packages/b/tsconfig.json".to_owned())
            ]
        );
    }

    #[test]
    fn a_group_that_fits_is_one_extraction() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let runs = RefCell::new(Vec::new());
        let result = collect(&grouped, |only| {
            runs.borrow_mut().push(only.map(str::to_owned));
            Ok(extraction(&["ts-api:a:.:x"], "checker"))
        })
        .unwrap();
        assert_eq!(*runs.borrow(), [None]);
        assert_eq!(result["metadata"]["limitations"], json!(["checker"]));
    }

    #[test]
    fn a_group_out_of_memory_is_read_one_tsconfig_at_a_time_and_merged() {
        let grouped = request(json!({
            "tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json", "packages/c/tsconfig.json"],
            "entrypoints": [{".": "packages/a/src/index.ts", "./b": "packages/b/src/index.ts"}],
        }));
        let runs = RefCell::new(Vec::new());
        let result = collect(&grouped, |only| {
            runs.borrow_mut().push(only.map(str::to_owned));
            match only {
                None => Err(anyhow::Error::new(OutOfMemory)),
                Some("packages/a/tsconfig.json") => Ok(extraction(&["ts-api:a:.:x", "ts-api:shared:.:s"], "checker")),
                Some("packages/b/tsconfig.json") => Ok(extraction(&["ts-api:b:.:y", "ts-api:shared:.:s"], "tolerated")),
                // A tsconfig owning none of the entry points has no API of its own.
                Some(_) => Ok(json!({"protocolVersion": 0, "schema": "api/v0", "entities": [], "relationships": [], "metadata": {"ecosystem": "typescript"}})),
            }
        })
        .unwrap();
        // The helper reads each tsconfig alone from the group's own request, which is never rewritten.
        assert_eq!(
            *runs.borrow(),
            [
                None,
                Some("packages/a/tsconfig.json".to_owned()),
                Some("packages/b/tsconfig.json".to_owned()),
                Some("packages/c/tsconfig.json".to_owned()),
            ]
        );
        let ids: Vec<&str> = result["entities"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entity| entity["id"].as_str())
            .collect();
        assert_eq!(ids, ["ts-api:a:.:x", "ts-api:b:.:y", "ts-api:shared:.:s"]);
        assert_eq!(result["metadata"]["limitations"], json!(["checker", "tolerated", READ_APART]));
        assert_eq!(result["metadata"]["ecosystem"], "typescript");
    }

    #[test]
    fn packages_read_alone_that_disagree_about_an_id_fail() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let client = |signature: &str| {
            json!({"protocolVersion": 0, "schema": "api/v0", "relationships": [],
                "entities": [{"id": "ts-api:@acme/sdk:.:Client", "kind": "export", "data": {"signature": signature}}]})
        };
        let error = collect(&grouped, |only| match only {
            None => Err(anyhow::Error::new(OutOfMemory)),
            Some("packages/a/tsconfig.json") => Ok(client("class Client")),
            Some(_) => Ok(client("class Client<T>")),
        })
        .unwrap_err();
        assert!(
            format!("{error:#}").contains("disagree about ts-api:@acme/sdk:.:Client"),
            "{error:#}"
        );
    }

    #[test]
    fn packages_of_one_name_in_two_directories_fail_and_warnings_are_kept() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let read = |id: &str, directory: &str, warning: &str| {
            json!({"protocolVersion": 0, "schema": "api/v0", "relationships": [], "warnings": [{"code": warning}],
                "entities": [{"id": id, "kind": "export"}],
                "metadata": {"packages": [{"name": "example", "directory": directory}]}})
        };
        let error = collect(&grouped, |only| match only {
            None => Err(anyhow::Error::new(OutOfMemory)),
            Some("packages/a/tsconfig.json") => Ok(read("ts-api:example:.:one", "packages/a", "first")),
            Some(_) => Ok(read("ts-api:example:.:two", "packages/b", "second")),
        })
        .unwrap_err();
        assert!(format!("{error:#}").contains("two named example"), "{error:#}");
        let merged = collect(&grouped, |only| match only {
            None => Err(anyhow::Error::new(OutOfMemory)),
            Some("packages/a/tsconfig.json") => Ok(read("ts-api:example:.:one", "packages/a", "first")),
            Some(_) => Ok(read("ts-api:other:.:two", "packages/a", "second")),
        })
        .unwrap();
        assert_eq!(merged["warnings"], json!([{"code": "first"}, {"code": "second"}]));
        assert!(merged["metadata"].get("packages").is_none());
    }

    #[test]
    fn a_tsconfig_out_of_memory_alone_is_named() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/big/tsconfig.json"]}));
        let error = collect(&grouped, |only| match only {
            Some("packages/a/tsconfig.json") => Ok(extraction(&["ts-api:a:.:x"], "checker")),
            _ => Err(anyhow::Error::new(OutOfMemory)),
        })
        .unwrap_err();
        // Its summary is the built-in's own words; the package that ran out of memory alone is its first error's location.
        let failed = Failed::summarized(&error, Summaries::Sdk);
        assert_eq!(
            failed.summary,
            "The TypeScript program ran out of memory reading one package alone: name its entry points, or give Node more memory"
        );
        let first = failed.first.unwrap();
        assert_eq!(first.path.as_deref(), Some("packages/big/tsconfig.json"));
        assert!(
            first.message.contains("its 2 packages read together, and this one read alone"),
            "{first}"
        );
    }

    #[test]
    fn only_running_out_of_memory_in_a_group_splits_it() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let runs = RefCell::new(0);
        let failed = collect(&grouped, |_| {
            *runs.borrow_mut() += 1;
            Err(anyhow!("TypeScript analysis failed"))
        });
        assert!(failed.is_err());
        assert_eq!(*runs.borrow(), 1);
        // One tsconfig has nothing to split.
        let single = request(json!({"tsconfigs": ["packages/a/tsconfig.json"]}));
        let error = collect(&single, |_| Err(anyhow::Error::new(OutOfMemory))).unwrap_err();
        assert!(is_out_of_memory(&error));
    }
}
