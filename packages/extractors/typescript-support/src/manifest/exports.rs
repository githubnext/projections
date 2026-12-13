//! The public subpaths a manifest declares and the code targets each set of environment conditions reaches, as the
//! extractor reads them (`mappings` in `entries.ts`, `conditions.ts`, `codeTarget` in `outputs.ts`), and which of a
//! subpath's branches are entries of their own.

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::BTreeSet;

use super::constants::{ROOT_SUBPATH, SUBPATH_PREFIX};
use super::rules::{ends_with_any, holds, rules};

/// A JSON value with its objects' keys in the order the manifest writes them, since TypeScript (and Node) take the
/// first condition that matches.
#[derive(Debug, Default)]
pub enum Ordered {
    /// A field the manifest doesn't have.
    #[default]
    Missing,
    Null,
    Text(String),
    List(Vec<Ordered>),
    /// An object's entries in the order it writes them.
    Object(Vec<(String, Ordered)>),
    /// A boolean or a number.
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

/// The fields of a manifest that declare its public API.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub(super) struct Manifest {
    exports: Ordered,
    types: Option<Value>,
    typings: Option<Value>,
}

/// One public subpath (`.`, `./client`, `./features/*`) and the targets each set of environment conditions reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subpath {
    pub subpath: String,
    pub branches: Vec<Branch>,
}

/// The code targets a subpath reaches under one set of environment conditions (none for its default), as the manifest
/// writes them (`./dist/index.d.mts`), each once and sorted. Empty when it reaches only data or styles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub conditions: Vec<String>,
    pub targets: Vec<String>,
}

/// The public subpaths of the package whose manifest is `text`, in the order it declares them, each with its
/// condition branches in the order TypeScript reaches them. A subpath excluded with `null` has none; text that isn't a
/// JSON manifest declares nothing.
pub fn exports(text: &[u8]) -> Vec<Subpath> {
    serde_json::from_slice::<Manifest>(text).map(declared).unwrap_or_default()
}

/// [`exports`] of a parsed manifest.
pub(super) fn declared(manifest: Manifest) -> Vec<Subpath> {
    mappings(manifest)
        .into_iter()
        .filter(|(_, value)| !matches!(value, Ordered::Null))
        .map(|(subpath, value)| {
            let mut found = Vec::new();
            branches(&value, &[], &mut found);
            let branches = found
                .into_iter()
                .map(|(conditions, targets)| Branch {
                    conditions,
                    targets: code_targets(targets),
                })
                .collect();
            Subpath { subpath, branches }
        })
        .collect()
}

/// Every subpath key the manifest whose `exports` (else `types` or `typings`) is in `manifest` declares, as [`exports`]
/// reads them, with whether it maps to `null`: a key [`super::patterns::subpath_key`] resolves a subpath through, which
/// a `null` excludes. [`exports`] leaves those keys out.
pub fn subpath_keys(manifest: &Value) -> Vec<(String, bool)> {
    Manifest::deserialize(manifest)
        .map(|manifest| {
            mappings(manifest)
                .into_iter()
                .map(|(subpath, value)| (subpath, matches!(value, Ordered::Null)))
                .collect()
        })
        .unwrap_or_default()
}

/// A manifest's public subpaths and what each maps to: `exports`, an object of subpaths when any key is one and
/// otherwise the root's, or without it `types` (else `typings`) for the root.
fn mappings(manifest: Manifest) -> Vec<(String, Ordered)> {
    match manifest.exports {
        Ordered::Object(map) if map.iter().any(|(key, _)| key.starts_with(SUBPATH_PREFIX)) => map,
        Ordered::Missing => manifest
            .types
            .or(manifest.typings)
            .map(|types| vec![(ROOT_SUBPATH.to_owned(), Ordered::from(&types))])
            .unwrap_or_default(),
        exports => vec![(ROOT_SUBPATH.to_owned(), exports)],
    }
}

/// Whether a condition chooses a module format or its types rather than an environment (`react-server`, `node`):
/// these don't label an entry.
fn format(condition: &str) -> bool {
    let conditions = &rules().conditions;
    holds(&conditions.format, condition) || condition.starts_with(conditions.versioned_types_prefix.as_str())
}

/// Whether TypeScript always matches a condition.
fn always(condition: &str) -> bool {
    holds(&rules().conditions.always, condition)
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

/// The targets each set of environment conditions reaches, merged by conditions in the order first reached: `types`
/// first among the format conditions where a condition object names one that always resolves, and no condition after
/// a `types` or `default` that always resolves, which TypeScript never reaches.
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
            match reachable
                .iter()
                .find(|(key, item)| *key == rules().conditions.preferred && total(item))
            {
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

/// A branch's targets that can be code, each once and sorted (`[...new Set(targets)].toSorted().filter(codeTarget)`).
fn code_targets(targets: Vec<String>) -> Vec<String> {
    targets
        .into_iter()
        .collect::<BTreeSet<String>>()
        .into_iter()
        .filter(|target| code_target(target))
        .collect()
}

/// Whether an export target can be code: a script or declaration file, or a path or pattern without an extension.
/// A subpath that exports only data or styles (`./package.json`, `./styles.css`) has no API.
pub fn code_target(target: &str) -> bool {
    match extension(target) {
        None => true,
        Some(_) => ends_with_any(target, &rules().extensions.code),
    }
}

/// The extension of a path's last segment as Node's `path.extname` finds it: from its last `.`, unless that `.` is
/// the segment's first character (`.eslintrc` has none).
pub(super) fn extension(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rfind('.').filter(|dot| *dot > 0).map(|dot| &name[dot..])
}

/// A subpath labelled with the environment conditions it is reached under, if any: `./query (react-server)`.
pub fn label(subpath: &str, conditions: &[String]) -> String {
    if conditions.is_empty() {
        subpath.to_owned()
    } else {
        format!("{subpath} ({})", conditions.join(", "))
    }
}

/// Which of one subpath's condition branches (their conditions and sources, fewest conditions first) are entries, under
/// which label (`labelled` in `conditions.ts`): when every branch reaches the same sources, the one with the fewest
/// conditions, unlabelled; otherwise each branch whose sources differ from those of every branch enclosing it,
/// labelled with its conditions.
pub fn labels(subpath: &str, branches: &[(&[String], BTreeSet<&str>)]) -> Vec<Option<String>> {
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
