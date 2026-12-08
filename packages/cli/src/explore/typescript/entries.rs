//! A package's public entry points as `typescript-public-api` reads them from `package.json` (`exports`, else
//! `types` or `typings`), and the source file each comes from: committed under its own name or beside it (`index.js`
//! from `index.ts`), built from it under a tsconfig's layout, or, for build output that isn't committed and that no
//! tsconfig maps, the same path under `src/`.

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::BTreeSet;

use super::tsconfig::{join, with_source_extensions};

/// One public subpath under some environment conditions (none for its default), and the project-relative files
/// they name.
#[derive(Clone, Debug)]
pub(super) struct Export {
    pub subpath: String,
    pub conditions: Vec<String>,
    pub targets: Vec<String>,
}

impl Export {
    /// A pattern subpath (`./features/*`), which no one file stands for.
    pub(super) fn wildcard(&self) -> bool {
        self.subpath.contains('*') || self.targets.iter().any(|target| target.contains('*'))
    }

    /// The subpath as the extractor labels it, with its environment conditions: `./query (react-server)`.
    pub(super) fn label(&self) -> String {
        label(&self.subpath, &self.conditions)
    }
}

/// A subpath labelled with the environment conditions it is reached under, if any.
pub(super) fn label(subpath: &str, conditions: &[String]) -> String {
    if conditions.is_empty() {
        subpath.to_owned()
    } else {
        format!("{subpath} ({})", conditions.join(", "))
    }
}

/// A manifest's `exports` value with its objects' keys in the order it writes them, since TypeScript takes the first
/// condition that matches.
#[derive(Debug, Default)]
pub(super) enum Ordered {
    #[default]
    Missing,
    Null,
    Text(String),
    List(Vec<Ordered>),
    Object(Vec<(String, Ordered)>),
    Other,
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Values;
        impl<'de> Visitor<'de> for Values {
            type Value = Ordered;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_unit<E>(self) -> Result<Ordered, E> {
                Ok(Ordered::Null)
            }
            fn visit_none<E>(self) -> Result<Ordered, E> {
                Ok(Ordered::Null)
            }
            fn visit_bool<E>(self, _: bool) -> Result<Ordered, E> {
                Ok(Ordered::Other)
            }
            fn visit_i64<E>(self, _: i64) -> Result<Ordered, E> {
                Ok(Ordered::Other)
            }
            fn visit_u64<E>(self, _: u64) -> Result<Ordered, E> {
                Ok(Ordered::Other)
            }
            fn visit_f64<E>(self, _: f64) -> Result<Ordered, E> {
                Ok(Ordered::Other)
            }
            fn visit_str<E>(self, text: &str) -> Result<Ordered, E> {
                Ok(Ordered::Text(text.to_owned()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Ordered, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Ordered::List(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Ordered::Object(entries))
            }
        }
        deserializer.deserialize_any(Values)
    }
}

impl From<&Value> for Ordered {
    fn from(value: &Value) -> Self {
        match value {
            Value::Null => Ordered::Null,
            Value::String(text) => Ordered::Text(text.clone()),
            Value::Array(items) => Ordered::List(items.iter().map(Ordered::from).collect()),
            Value::Object(map) => Ordered::Object(map.iter().map(|(key, value)| (key.clone(), value.into())).collect()),
            _ => Ordered::Other,
        }
    }
}

/// Directories that conventionally hold build output.
const BUILD: [&str; 4] = ["dist", "build", "out", "lib"];
/// Subdirectories of build output that hold one flavor of it (`dist/types`, `dist/esm`).
const FLAVORS: [&str; 5] = ["types", "esm", "cjs", "es", "mjs"];

/// Whether a condition chooses a module format or its types rather than an environment (`react-server`, `node`):
/// these don't label an entry.
fn format(condition: &str) -> bool {
    ["import", "require", "module", "module-sync", "default", "types"].contains(&condition) || condition.starts_with("types@")
}

/// Whether TypeScript always matches a condition.
fn always(condition: &str) -> bool {
    condition == "types" || condition == "default"
}

/// Whether a target always resolves, ending TypeScript's search there: a path, `null` (which excludes the subpath), a
/// list with such an entry, or a condition object whose `types` or `default` does. A condition object without one can
/// match nothing, and the search falls through to the keys after it.
fn total(value: &Ordered) -> bool {
    match value {
        Ordered::Text(_) | Ordered::Null => true,
        Ordered::List(items) => items.iter().any(total),
        Ordered::Object(keys) => keys.iter().any(|(key, item)| always(key) && total(item)),
        _ => false,
    }
}

/// The targets each set of environment conditions reaches, as the extractor reads them: `types` first among the
/// format conditions where a condition object names one that always resolves, and no condition after a `types` or
/// `default` that always resolves, which TypeScript never reaches.
fn branches(value: &Ordered, conditions: &[String], found: &mut Vec<(Vec<String>, Vec<String>)>) {
    match value {
        Ordered::Text(target) => match found.iter_mut().find(|(reached, _)| reached == conditions) {
            Some((_, targets)) => targets.push(target.clone()),
            None => found.push((conditions.to_vec(), vec![target.clone()])),
        },
        Ordered::List(items) => items.iter().for_each(|item| branches(item, conditions, found)),
        Ordered::Object(keys) => {
            let reachable = match keys.iter().position(|(key, item)| always(key) && total(item)) {
                Some(last) => &keys[..=last],
                None => &keys[..],
            };
            match reachable.iter().find(|(key, item)| key == "types" && total(item)) {
                Some((_, types)) => branches(types, conditions, found),
                None => reachable
                    .iter()
                    .filter(|(key, _)| format(key))
                    .for_each(|(_, item)| branches(item, conditions, found)),
            }
            for (key, item) in reachable.iter().filter(|(key, _)| !format(key)) {
                let mut nested = conditions.to_vec();
                nested.push(key.clone());
                branches(item, &nested, found);
            }
        }
        _ => {}
    }
}

/// Which of one subpath's condition branches (their conditions and sources) are entries, under which label, as the
/// extractor decides: when every branch reaches the same sources, the one with the fewest conditions, unlabelled;
/// otherwise each branch whose sources differ from those of every branch enclosing it, labelled with its conditions.
pub(super) fn labels(subpath: &str, branches: &[(&[String], BTreeSet<&str>)]) -> Vec<Option<String>> {
    let Some((_, first)) = branches.first() else {
        return Vec::new();
    };
    if branches.iter().all(|(_, files)| files == first) {
        let fewest = (0..branches.len()).min_by_key(|index| branches[*index].0.len());
        return (0..branches.len())
            .map(|index| (Some(index) == fewest).then(|| subpath.to_owned()))
            .collect();
    }
    branches
        .iter()
        .map(|(conditions, files)| {
            let enclosed = branches
                .iter()
                .any(|(other, others)| other.len() < conditions.len() && conditions.starts_with(other) && others == files);
            (!enclosed).then(|| label(subpath, conditions))
        })
        .collect()
}

/// Whether a target can be code: a script or declaration file, or a path without an extension.
pub(super) fn code(target: &str) -> bool {
    let name = target.rsplit('/').next().unwrap_or(target);
    !name.contains('.')
        || [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"]
            .iter()
            .any(|extension| name.ends_with(extension))
}

/// The public subpaths of the package whose manifest is `text` in project-relative `directory`, each with its
/// code targets under each set of environment conditions; subpaths that export only data or styles (`./package.json`)
/// have none and are left out, which the second value says.
pub(super) fn exports(text: &[u8], directory: &str) -> (Vec<Export>, bool) {
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Manifest {
        exports: Ordered,
        types: Option<Value>,
        typings: Option<Value>,
    }
    let Ok(manifest) = serde_json::from_slice::<Manifest>(text) else {
        return (Vec::new(), false);
    };
    let mappings: Vec<(String, Ordered)> = match manifest.exports {
        Ordered::Object(map) if map.iter().any(|(key, _)| key.starts_with('.')) => map,
        Ordered::Missing => manifest
            .types
            .or(manifest.typings)
            .map(|types| vec![(".".to_owned(), Ordered::from(&types))])
            .unwrap_or_default(),
        exports => vec![(".".to_owned(), exports)],
    };
    let mut skipped = false;
    let mut exports = Vec::new();
    for (subpath, value) in mappings.into_iter().filter(|(_, value)| !matches!(value, Ordered::Null)) {
        let mut found = Vec::new();
        branches(&value, &[], &mut found);
        let found: Vec<Export> = found
            .into_iter()
            .map(|(conditions, targets)| Export {
                subpath: subpath.clone(),
                conditions,
                targets: targets
                    .into_iter()
                    .filter(|target| code(target))
                    .filter_map(|target| join(directory, &target))
                    .collect::<BTreeSet<String>>()
                    .into_iter()
                    .collect(),
            })
            .filter(|export| !export.targets.is_empty())
            .collect();
        skipped |= found.is_empty();
        exports.extend(found);
    }
    (exports, skipped)
}

/// The files the extractor tries for a target by itself: the target, its same-stem TypeScript source, and its
/// declarations. Any other source must be named in `inputs.entrypoints`.
pub(super) fn discoverable(target: &str) -> Vec<String> {
    let swap = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .find_map(|(from, to)| target.strip_suffix(from).map(|stem| format!("{stem}{to}")))
            .unwrap_or_else(|| target.to_owned())
    };
    vec![
        target.to_owned(),
        swap(&[(".mjs", ".mts"), (".cjs", ".cts"), (".jsx", ".ts"), (".js", ".ts")]),
        swap(&[(".mjs", ".d.mts"), (".cjs", ".d.cts"), (".js", ".d.ts")]),
    ]
}

/// Directories of tests and tooling, whose files a pattern doesn't expose as API.
pub(super) const TOOLING: [&str; 11] = [
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "e2e",
    "scripts",
    "script",
    "examples",
    "fixtures",
    "bench",
];

/// Whether a file a pattern matched is one the package exposes, as the extractor decides: not a test, nor in a tests or
/// tooling directory below the directory the pattern's fixed start names, nor a declaration file a pattern of sources
/// (`*.ts`) caught.
fn exposed(pattern: &str, file: &str) -> bool {
    let start = &pattern[..pattern.find('*').unwrap_or(pattern.len())];
    let below = file.get(start.rfind('/').map_or(0, |slash| slash + 1)..).unwrap_or(file);
    let mut directories: Vec<&str> = below.split('/').collect();
    let name = directories.pop().unwrap_or(file);
    let declaration = |path: &str| [".d.ts", ".d.mts", ".d.cts"].iter().any(|extension| path.ends_with(extension));
    !name.contains(".test.")
        && !name.contains(".spec.")
        && !directories.iter().any(|directory| TOOLING.contains(directory))
        && (!declaration(file) || declaration(pattern))
}

/// The subpaths a pattern export (`./features/*` to `src/features/*.ts`) has among `files`, each with its file: as in
/// Node's subpath patterns, every `*` in the pattern stands for the same text, which takes the subpath's `*`'s place.
/// Tests and tooling directories under the pattern aren't the package's API, so they are left out.
pub(super) fn expand<'a>(subpath: &str, pattern: &str, files: impl IntoIterator<Item = &'a str>) -> Vec<(String, String)> {
    let pieces: Vec<&str> = pattern.split('*').collect();
    let fixed: usize = pieces.iter().map(|piece| piece.len()).sum();
    let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
        return Vec::new();
    };
    if pieces.len() < 2 || subpath.matches('*').count() != 1 {
        return Vec::new();
    }
    files
        .into_iter()
        .filter(|file| file.len() > fixed && file.starts_with(first) && file.ends_with(last))
        .filter_map(|file| {
            let extra = file.len() - fixed;
            if !extra.is_multiple_of(pieces.len() - 1) {
                return None;
            }
            let star = file.get(first.len()..first.len() + extra / (pieces.len() - 1))?;
            (pieces.join(star) == file && exposed(pattern, file)).then(|| (subpath.replacen('*', star, 1), file.to_owned()))
        })
        .collect()
}

/// The committed files `target` may name, in the order the extractor tries them: itself, its same-stem source (the
/// output's own flavor first) or declarations, or, without an extension, a module's.
pub(super) fn committed(files: &BTreeSet<&str>, target: &str) -> Vec<String> {
    let name = target.rsplit('/').next().unwrap_or(target);
    let mut candidates = vec![target.to_owned()];
    candidates.extend(with_source_extensions(target));
    for (output, declaration) in [(".mjs", ".d.mts"), (".cjs", ".d.cts"), (".js", ".d.ts")] {
        if let Some(stem) = target.strip_suffix(output) {
            candidates.push(format!("{stem}{declaration}"));
        }
    }
    if !name.contains('.') {
        candidates.extend(with_source_extensions(&format!("{target}/index.ts")));
        candidates.extend(
            [".d.ts", ".d.mts", ".d.cts"]
                .iter()
                .flat_map(|extension| [format!("{target}{extension}"), format!("{target}/index{extension}")]),
        );
    }
    let mut seen = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|candidate| files.contains(candidate.as_str()) && seen.insert(candidate.clone()))
        .collect()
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
        let (exports_found, skipped) = exports(manifest.to_string().as_bytes(), "packages/a");
        assert!(skipped);
        let found: Vec<(String, Vec<String>)> = exports_found.into_iter().map(|export| (export.subpath, export.targets)).collect();
        assert_eq!(
            found,
            [
                (".".to_owned(), vec!["packages/a/dist/index.d.mts".to_owned()]),
                ("./features/*".to_owned(), vec!["packages/a/src/features/*.ts".to_owned()]),
            ]
        );
        assert_eq!(exports(br#"{"types": "./index.d.ts"}"#, "").0[0].targets, ["index.d.ts"]);
        assert_eq!(
            expand(
                "./features/*",
                "a/src/features/*.ts",
                [
                    "a/src/features/one.ts",
                    "a/src/features/deep/two.ts",
                    "a/src/x.ts",
                    "a/src/features/one.test.ts",
                    "a/src/features/__tests__/three.ts",
                    "a/src/features/one.d.ts",
                ]
            ),
            [
                ("./features/one".to_owned(), "a/src/features/one.ts".to_owned()),
                ("./features/deep/two".to_owned(), "a/src/features/deep/two.ts".to_owned()),
            ]
        );
        // A tests directory the `*` stands for is no more the API than one below it.
        assert_eq!(
            expand(
                "./*",
                "a/src/*/index.ts",
                ["a/src/one/index.ts", "a/src/__tests__/index.ts", "a/src/one/fixtures/index.ts"]
            ),
            [("./one".to_owned(), "a/src/one/index.ts".to_owned())]
        );
        assert_eq!(
            expand("./*", "a/fixtures/*.ts", ["a/fixtures/one.ts"]),
            [("./one".to_owned(), "a/fixtures/one.ts".to_owned())]
        );
        assert_eq!(discoverable("a/index.mjs"), ["a/index.mjs", "a/index.mts", "a/index.d.mts"]);
    }

    #[test]
    fn environment_conditions_are_their_own_branches_in_the_order_typescript_reads_them() {
        let branches = |text: &str| -> Vec<(String, Vec<String>)> {
            exports(text.as_bytes(), "")
                .0
                .into_iter()
                .map(|export| (export.label(), export.targets))
                .collect()
        };
        let both = |stem: &str| vec![format!("dist/{stem}.d.cts"), format!("dist/{stem}.d.mts")];
        assert_eq!(
            branches(
                r#"{"exports": {".": {
                    "react-server": {"import": {"types": "./dist/server.d.mts"}, "require": {"types": "./dist/server.d.cts"}},
                    "import": {"types": "./dist/index.d.mts", "default": "./dist/index.mjs"},
                    "require": {"types": "./dist/index.d.cts", "default": "./dist/index.cjs"}
                }}}"#
            ),
            [(".".to_owned(), both("index")), (". (react-server)".to_owned(), both("server"))]
        );
        // TypeScript stops at `types` and `default`, so a condition after them is never reached.
        assert_eq!(
            branches(r#"{"exports": {"types": "./a.d.ts", "react-server": "./b.js", "default": "./a.js"}}"#),
            [(".".to_owned(), vec!["a.d.ts".to_owned()])]
        );
        assert_eq!(
            branches(r#"{"exports": {"default": "./a.js", "react-server": "./b.js"}}"#),
            [(".".to_owned(), vec!["a.js".to_owned()])]
        );
        // That includes the format conditions after them, and the conditions nested in those.
        assert_eq!(
            branches(r#"{"exports": {"default": "./a.js", "import": {"react-server": "./missing.js", "default": "./a.js"}}}"#),
            [(".".to_owned(), vec!["a.js".to_owned()])]
        );
        // A `default` that can match nothing falls through to the conditions after it.
        assert_eq!(
            branches(r#"{"exports": {"default": {"react-server": "./s.js"}, "browser": "./b.js"}}"#),
            [
                (". (react-server)".to_owned(), vec!["s.js".to_owned()]),
                (". (browser)".to_owned(), vec!["b.js".to_owned()]),
            ]
        );
        assert_eq!(
            branches(r#"{"exports": {"./q": {"react-server": {"node": "./n.js", "default": "./s.js"}, "default": "./a.js"}}}"#),
            [
                ("./q".to_owned(), vec!["a.js".to_owned()]),
                ("./q (react-server)".to_owned(), vec!["s.js".to_owned()]),
                ("./q (react-server, node)".to_owned(), vec!["n.js".to_owned()]),
            ]
        );
    }

    #[test]
    fn a_condition_is_an_entry_only_when_it_reaches_sources_of_its_own() {
        let conditions = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let (none, server, nested) = (
            conditions(&[]),
            conditions(&["react-server"]),
            conditions(&["react-server", "node"]),
        );
        let files = |names: &[&'static str]| names.iter().copied().collect::<BTreeSet<&str>>();
        let labelled = |branches: &[(&[String], BTreeSet<&str>)]| labels(".", branches);
        assert_eq!(
            labelled(&[(&none, files(&["index.ts"])), (&server, files(&["server.ts"]))]),
            [Some(".".to_owned()), Some(". (react-server)".to_owned())]
        );
        assert_eq!(
            labelled(&[(&none, files(&["index.ts"])), (&server, files(&["index.ts"]))]),
            [Some(".".to_owned()), None]
        );
        // Without a default, conditions that agree are the subpath's one entry.
        assert_eq!(
            labelled(&[(&server, files(&["index.ts"])), (&nested, files(&["index.ts"]))]),
            [Some(".".to_owned()), None]
        );
        assert_eq!(
            labelled(&[
                (&none, files(&["index.ts"])),
                (&server, files(&["server.ts"])),
                (&nested, files(&["server.ts"]))
            ]),
            [Some(".".to_owned()), Some(". (react-server)".to_owned()), None]
        );
    }

    #[test]
    fn output_names_find_committed_and_conventional_sources() {
        let files: BTreeSet<&str> = [
            "a/src/index.ts",
            "a/src/client.ts",
            "b/index.ts",
            "c/index.js",
            "c/index.d.ts",
            "d/x.ts",
        ]
        .into_iter()
        .collect();
        assert_eq!(committed(&files, "c/index.js"), ["c/index.js", "c/index.d.ts"]);
        assert_eq!(committed(&files, "b/index.js"), ["b/index.ts"]);
        assert!(committed(&files, "a/dist/index.d.ts").is_empty());
        assert_eq!(conventional(&files, "a", "a/dist/index.d.mts").as_deref(), Some("a/src/index.ts"));
        assert_eq!(
            conventional(&files, "a", "a/dist/types/client.d.ts").as_deref(),
            Some("a/src/client.ts")
        );
        assert_eq!(conventional(&files, "a", "a/types/index.d.ts"), None);
    }
}
