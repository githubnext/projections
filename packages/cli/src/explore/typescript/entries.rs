//! A package's public entry points as `typescript-public-api` reads them from `package.json` (`exports`, else
//! `types` or `typings`), and the source file each comes from: committed under its own name or beside it (`index.js`
//! from `index.ts`), built from it under a tsconfig's layout, or, for build output that isn't committed and that no
//! tsconfig maps, the same path under `src/`.

use serde_json::Value;
use std::collections::BTreeSet;

use super::tsconfig::{join, with_source_extensions};

/// One public subpath and the project-relative files its conditions name.
#[derive(Clone, Debug)]
pub(super) struct Export {
    pub subpath: String,
    pub targets: Vec<String>,
}

impl Export {
    /// A pattern subpath (`./features/*`), which no one file stands for.
    pub(super) fn wildcard(&self) -> bool {
        self.subpath.contains('*') || self.targets.iter().any(|target| target.contains('*'))
    }
}

/// Directories that conventionally hold build output.
const BUILD: [&str; 4] = ["dist", "build", "out", "lib"];
/// Subdirectories of build output that hold one flavor of it (`dist/types`, `dist/esm`).
const FLAVORS: [&str; 5] = ["types", "esm", "cjs", "es", "mjs"];

/// The conditions' targets, `types` first where a condition object names it, as the extractor reads them.
fn targets(value: &Value) -> Vec<String> {
    match value {
        Value::String(target) => vec![target.clone()],
        Value::Array(items) => items.iter().flat_map(targets).collect(),
        Value::Object(conditions) => match conditions.get("types") {
            Some(types) => targets(types),
            None => conditions.values().flat_map(targets).collect(),
        },
        _ => Vec::new(),
    }
}

/// Whether a target can be code: a script or declaration file, or a path without an extension.
fn code(target: &str) -> bool {
    let name = target.rsplit('/').next().unwrap_or(target);
    !name.contains('.')
        || [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"]
            .iter()
            .any(|extension| name.ends_with(extension))
}

/// The public subpaths of the package whose manifest is `manifest` in project-relative `directory`, each with its
/// code targets; subpaths that export only data or styles (`./package.json`) have none and are left out.
pub(super) fn exports(manifest: &Value, directory: &str) -> Vec<Export> {
    let mappings: Vec<(String, &Value)> = match manifest.get("exports") {
        Some(Value::Object(map)) if map.keys().any(|key| key.starts_with('.')) => {
            map.iter().map(|(key, value)| (key.clone(), value)).collect()
        }
        Some(exports) => vec![(".".to_owned(), exports)],
        None => ["types", "typings"]
            .iter()
            .find_map(|field| manifest.get(*field))
            .map(|types| vec![(".".to_owned(), types)])
            .unwrap_or_default(),
    };
    mappings
        .into_iter()
        .filter_map(|(subpath, value)| {
            let targets: BTreeSet<String> = targets(value)
                .into_iter()
                .filter(|target| code(target))
                .filter_map(|target| join(directory, &target))
                .collect();
            (!targets.is_empty()).then(|| Export {
                subpath,
                targets: targets.into_iter().collect(),
            })
        })
        .collect()
}

/// The committed file `target` names: itself, its same-stem source or declarations, or, without an extension, a
/// module's.
pub(super) fn committed(files: &BTreeSet<&str>, target: &str) -> Option<String> {
    let name = target.rsplit('/').next().unwrap_or(target);
    let mut candidates = vec![target.to_owned()];
    candidates.extend(with_source_extensions(target));
    if !name.contains('.') {
        candidates.extend(with_source_extensions(&format!("{target}/index.ts")));
        candidates.extend(
            [".d.ts", ".d.mts", ".d.cts"]
                .iter()
                .flat_map(|extension| [format!("{target}{extension}"), format!("{target}/index{extension}")]),
        );
    }
    candidates.into_iter().find(|candidate| files.contains(candidate.as_str()))
}

/// For build output that isn't committed (`dist/types/index.d.ts`), the source at the same path under `src/`
/// (`src/index.ts`), when there is one: what a proposal names as the entry point, for the person adopting it to check.
pub(super) fn conventional(files: &BTreeSet<&str>, directory: &str, target: &str) -> Option<String> {
    let relative = if directory.is_empty() {
        target
    } else {
        target.strip_prefix(&format!("{directory}/"))?
    };
    let (first, rest) = relative.split_once('/')?;
    if !BUILD.contains(&first) {
        return None;
    }
    let unflavored = rest
        .split_once('/')
        .filter(|(flavor, _)| FLAVORS.contains(flavor))
        .map(|(_, rest)| rest);
    [Some(rest), unflavored]
        .into_iter()
        .flatten()
        .flat_map(|rest| with_source_extensions(&join(directory, &format!("src/{rest}")).unwrap_or_default()))
        .find(|candidate| files.contains(candidate.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exports_skip_data_and_styles_and_prefer_types() {
        let manifest = json!({"exports": {
            ".": {"types": "./dist/index.d.mts", "import": "./dist/index.mjs"},
            "./package.json": "./package.json",
            "./styles.css": "./dist/styles.css",
            "./features/*": "./src/features/*.ts",
        }});
        let found: Vec<(String, Vec<String>)> = exports(&manifest, "packages/a")
            .into_iter()
            .map(|export| (export.subpath, export.targets))
            .collect();
        assert_eq!(
            found,
            [
                (".".to_owned(), vec!["packages/a/dist/index.d.mts".to_owned()]),
                ("./features/*".to_owned(), vec!["packages/a/src/features/*.ts".to_owned()]),
            ]
        );
        assert_eq!(exports(&json!({"types": "./index.d.ts"}), "")[0].targets, ["index.d.ts"]);
    }

    #[test]
    fn output_names_find_committed_and_conventional_sources() {
        let files: BTreeSet<&str> = ["a/src/index.ts", "a/src/client.ts", "b/index.ts"].into_iter().collect();
        assert_eq!(committed(&files, "b/index.js").as_deref(), Some("b/index.ts"));
        assert_eq!(committed(&files, "a/dist/index.d.ts"), None);
        assert_eq!(conventional(&files, "a", "a/dist/index.d.mts").as_deref(), Some("a/src/index.ts"));
        assert_eq!(
            conventional(&files, "a", "a/dist/types/client.d.ts").as_deref(),
            Some("a/src/client.ts")
        );
        assert_eq!(conventional(&files, "a", "a/types/index.d.ts"), None);
    }
}
