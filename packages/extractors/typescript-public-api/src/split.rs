//! A grouped extraction that runs out of heap, read again one package at a time.
//!
//! `projections explore` groups a monorepo's small packages into one definition (`inputs.tsconfigs`, with one subpath
//! map per package in `inputs.entrypoints` when any needs entry points), sized from the working tree, so that a
//! revision is one extraction rather than one per package. Grouping only saves work: a declaration's ID is its
//! package, subpath and name, so a grouped extraction is the union of the packages' own. An older revision may
//! still need far more memory for the same packages (its tsconfigs' `paths` reaching a large app, say); when the
//! group runs out of heap there, that revision alone is read one package at a time and the results merged.

use anyhow::{Result, anyhow};
use projections_extractor_typescript_support::is_out_of_memory;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What a merged extraction says about how it was read.
const READ_APART: &str = "Its packages ran out of memory read together at this revision, so each was read alone and the results merged; declarations are the same either way.";

/// The extraction of `request`, run by `run`. When a grouped request runs out of heap, each of its packages is run
/// alone and their extractions merged; a package that runs out of heap alone fails, naming its tsconfig.
pub fn collect_grouped(request: &Value, mut run: impl FnMut(&Value) -> Result<Value>) -> Result<Value> {
    let error = match run(request) {
        Ok(extraction) => return Ok(extraction),
        Err(error) => error,
    };
    let Some(packages) = is_out_of_memory(&error).then(|| packages(request)).flatten() else {
        return Err(error);
    };
    let count = packages.len();
    let mut extractions = Vec::with_capacity(count);
    for (tsconfig, alone) in packages {
        let extraction = run(&alone).map_err(|error| {
            if is_out_of_memory(&error) {
                anyhow!(
                    "The TypeScript program ran out of memory: its {count} packages read together, and {tsconfig}'s read alone. \
                     Name that package's entry points (inputs.entrypoints) so its program holds only what they import, \
                     or give Node more memory: set NODE_OPTIONS to --max-old-space-size=<MiB> and list NODE_OPTIONS in \
                     the definition's execution.environment"
                )
            } else {
                error.context(format!(
                    "{tsconfig}, read alone after its {count} packages ran out of memory together"
                ))
            }
        })?;
        extractions.push(extraction);
    }
    Ok(merge(extractions))
}

/// A grouped request's packages, each with the request that reads it alone: its tsconfig, and the entry point maps it
/// owns. An entry point belongs to the nearest tsconfig above it, as the extractor assigns it, or to the first when
/// none is above it. A tsconfig owning no entry points, where others name theirs, adds nothing to the group and isn't
/// read. None for a request that isn't grouped (fewer than two packages), which can't be split.
fn packages(request: &Value) -> Option<Vec<(String, Value)>> {
    let inputs = &request["projection"]["definition"]["inputs"];
    let tsconfigs: Vec<&str> = inputs["tsconfigs"].as_array()?.iter().filter_map(Value::as_str).collect();
    if tsconfigs.len() < 2 {
        return None;
    }
    let alone = |tsconfig: &str, entrypoints: Option<Vec<Value>>| {
        let mut request = request.clone();
        let inputs = &mut request["projection"]["definition"]["inputs"];
        inputs["tsconfigs"] = json!([tsconfig]);
        if let Some(entrypoints) = entrypoints {
            inputs["entrypoints"] = json!(entrypoints);
        }
        (tsconfig.to_owned(), request)
    };
    let items: Vec<Value> = match &inputs["entrypoints"] {
        Value::Null => return Some(tsconfigs.iter().map(|tsconfig| alone(tsconfig, None)).collect()),
        Value::Array(items) => items.clone(),
        item => vec![item.clone()],
    };
    let mut owned: Vec<Vec<Value>> = vec![Vec::new(); tsconfigs.len()];
    for item in items {
        let owner = first_path(&item).map_or(0, |file| owner(&tsconfigs, file));
        owned[owner].push(item);
    }
    let packages: Vec<_> = tsconfigs
        .iter()
        .zip(owned)
        .filter(|(_, items)| !items.is_empty())
        .map(|(tsconfig, items)| alone(tsconfig, Some(items)))
        .collect();
    (packages.len() > 1).then_some(packages)
}

/// The first source an entry point item names: a path, or a subpath map's first value.
fn first_path(item: &Value) -> Option<&str> {
    match item {
        Value::String(path) => Some(path),
        Value::Object(map) => map.values().find_map(Value::as_str),
        _ => None,
    }
}

/// The index of the tsconfig nearest above `file`: the one whose directory is the longest that holds it, else the
/// first.
fn owner(tsconfigs: &[&str], file: &str) -> usize {
    let file = normalize(file);
    tsconfigs
        .iter()
        .enumerate()
        .filter_map(|(index, tsconfig)| {
            let config = normalize(tsconfig);
            let directory = config.rsplit_once('/').map_or("", |(directory, _)| directory);
            let holds = directory.is_empty() || file.starts_with(&format!("{directory}/"));
            holds.then_some((directory.len(), index))
        })
        // The longest directory, the first of equal ones.
        .max_by(|(a, first), (b, second)| a.cmp(b).then(second.cmp(first)))
        .map_or(0, |(_, index)| index)
}

/// A repository-relative path without `./` segments, as the extractor resolves one.
fn normalize(path: &str) -> String {
    path.split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// The packages' extractions as one: every entity and relationship once (packages read alone may each report one
/// they share, such as a declaration two re-export), in ID order, and the first's metadata with every package's
/// limitations, saying how it was read.
fn merge(extractions: Vec<Value>) -> Value {
    let mut merged = extractions.first().cloned().unwrap_or_else(|| json!({}));
    for collection in ["entities", "relationships"] {
        let mut seen = BTreeSet::new();
        let mut items: Vec<Value> = extractions
            .iter()
            .flat_map(|extraction| extraction[collection].as_array().cloned().unwrap_or_default())
            .filter(|item| seen.insert(item["id"].as_str().unwrap_or_default().to_owned()))
            .collect();
        items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        merged[collection] = json!(items);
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
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use projections_extractor_typescript_support::OutOfMemory;
    use std::cell::RefCell;

    fn request(inputs: Value) -> Value {
        json!({"projection": {"definition": {"id": "api", "extractor": "typescript-public-api", "inputs": inputs}}})
    }

    fn inputs(request: &Value) -> &Value {
        &request["projection"]["definition"]["inputs"]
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
    fn a_group_that_fits_is_one_extraction() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let runs = RefCell::new(0);
        let result = collect_grouped(&grouped, |_| {
            *runs.borrow_mut() += 1;
            Ok(extraction(&["ts-api:a:.:x"], "checker"))
        })
        .unwrap();
        assert_eq!(*runs.borrow(), 1);
        assert_eq!(result["metadata"]["limitations"], json!(["checker"]));
    }

    #[test]
    fn a_group_out_of_memory_is_read_one_package_at_a_time_and_merged() {
        let grouped = request(json!({
            "tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"],
            "entrypoints": [{".": "packages/b/src/index.ts"}, {".": "./packages/a/src/index.ts", "./util": "packages/a/src/util.ts"}],
        }));
        let seen = RefCell::new(Vec::new());
        let result = collect_grouped(&grouped, |request| {
            seen.borrow_mut().push(inputs(request).clone());
            match inputs(request)["tsconfigs"].as_array().map(Vec::len) {
                Some(1) if inputs(request)["tsconfigs"][0] == "packages/a/tsconfig.json" => {
                    Ok(extraction(&["ts-api:a:.:x", "ts-api:shared:.:s"], "checker"))
                }
                Some(1) => Ok(extraction(&["ts-api:b:.:y", "ts-api:shared:.:s"], "tolerated")),
                _ => Err(anyhow::Error::new(OutOfMemory)),
            }
        })
        .unwrap();
        // Each package with the entry points it owns, by the nearest tsconfig above them.
        assert_eq!(
            seen.borrow()[1..],
            [
                json!({"tsconfigs": ["packages/a/tsconfig.json"], "entrypoints": [{".": "./packages/a/src/index.ts", "./util": "packages/a/src/util.ts"}]}),
                json!({"tsconfigs": ["packages/b/tsconfig.json"], "entrypoints": [{".": "packages/b/src/index.ts"}]}),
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
    fn a_package_out_of_memory_alone_is_named() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/big/tsconfig.json"]}));
        let error = collect_grouped(&grouped, |request| {
            if inputs(request)["tsconfigs"] == json!(["packages/a/tsconfig.json"]) {
                Ok(extraction(&["ts-api:a:.:x"], "checker"))
            } else {
                Err(anyhow::Error::new(OutOfMemory))
            }
        })
        .unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("its 2 packages read together, and packages/big/tsconfig.json's read alone"),
            "{message}"
        );
    }

    #[test]
    fn only_running_out_of_memory_in_a_group_splits_it() {
        let grouped = request(json!({"tsconfigs": ["packages/a/tsconfig.json", "packages/b/tsconfig.json"]}));
        let runs = RefCell::new(0);
        let failed = collect_grouped(&grouped, |_| {
            *runs.borrow_mut() += 1;
            Err(anyhow!("TypeScript analysis failed"))
        });
        assert!(failed.is_err());
        assert_eq!(*runs.borrow(), 1);
        // One package has nothing to split.
        let single = request(json!({"tsconfigs": ["packages/a/tsconfig.json"]}));
        let error = collect_grouped(&single, |_| Err(anyhow::Error::new(OutOfMemory))).unwrap_err();
        assert!(is_out_of_memory(&error));
    }

    #[test]
    fn an_entry_point_belongs_to_the_nearest_tsconfig_above_it() {
        let tsconfigs = ["tsconfig.json", "packages/a/tsconfig.json", "packages/a/nested/tsconfig.json"];
        assert_eq!(owner(&tsconfigs, "packages/a/nested/index.ts"), 2);
        assert_eq!(owner(&tsconfigs, "./packages/a/index.ts"), 1);
        assert_eq!(owner(&tsconfigs, "packages/ab/index.ts"), 0);
        assert_eq!(owner(&["packages/a/tsconfig.json", "packages/b/tsconfig.json"], "src/index.ts"), 0);
    }
}
