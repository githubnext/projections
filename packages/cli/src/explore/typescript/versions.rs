//! What `package.json` `typesVersions` maps a public subpath to, as the compiler reads it: the first table whose range
//! the compiler's version satisfies, an exact key before a pattern, and of patterns the one with the longest prefix.

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;

/// A manifest's `typesVersions` tables in the order it writes them, which decides which applies.
#[derive(Debug, Default)]
pub(super) struct Tables(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Tables {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = Tables;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Tables, A::Error> {
                let mut tables = Vec::new();
                while let Some(entry) = map.next_entry::<String, Value>()? {
                    tables.push(entry);
                }
                Ok(Tables(tables))
            }
        }
        deserializer.deserialize_map(Ordered)
    }
}

impl Tables {
    /// The `typesVersions` tables of a manifest's text, in order; none when it has none or isn't JSON.
    pub(super) fn of(text: &[u8]) -> Self {
        #[derive(serde::Deserialize)]
        struct Manifest {
            #[serde(rename = "typesVersions", default)]
            types_versions: Option<Tables>,
        }
        serde_json::from_slice::<Manifest>(text)
            .ok()
            .and_then(|manifest| manifest.types_versions)
            .unwrap_or_default()
    }
}

/// A version or partial version (`5`, `5.4`, `5.4.x`) as its three parts, missing or wildcard parts `None`.
fn parts(text: &str) -> Option<[Option<u32>; 3]> {
    let mut found = [None; 3];
    let mut pieces = text.strip_prefix('v').unwrap_or(text).split('.');
    found[0] = Some(pieces.next()?.parse().ok()?);
    for slot in found.iter_mut().skip(1) {
        match pieces.next() {
            None | Some("x" | "*") => {}
            Some(piece) => *slot = Some(piece.parse().ok()?),
        }
    }
    pieces.next().is_none().then_some(found)
}

/// A partial version's parts with the missing ones zero.
fn filled(parts: [Option<u32>; 3]) -> [Option<u32>; 3] {
    parts.map(|part| Some(part.unwrap_or(0)))
}

/// A comparison against a partial version: `(operator, version)`.
type Comparator = (&'static str, [Option<u32>; 3]);

/// One comparator of a range as `(operator, version)`, `^` and `~` as the pair of bounds they stand for.
fn comparators(token: &str) -> Option<Vec<Comparator>> {
    if token == "*" || token == "x" || token.is_empty() {
        return Some(Vec::new());
    }
    if let Some(text) = token.strip_prefix('^') {
        let lower = parts(text)?;
        let [major, minor, patch] = lower.map(|part| part.unwrap_or(0));
        let upper = match (major, lower[1], minor) {
            (0, Some(_), 0) if lower[2].is_some() => [Some(0), Some(0), Some(patch + 1)],
            (0, Some(_), _) => [Some(0), Some(minor + 1), Some(0)],
            _ => [Some(major + 1), Some(0), Some(0)],
        };
        return Some(vec![(">=", filled(lower)), ("<", upper)]);
    }
    if let Some(text) = token.strip_prefix('~') {
        let lower = parts(text)?;
        let [major, minor, _] = lower.map(|part| part.unwrap_or(0));
        let upper = if lower[1].is_some() {
            [Some(major), Some(minor + 1), Some(0)]
        } else {
            [Some(major + 1), Some(0), Some(0)]
        };
        return Some(vec![(">=", filled(lower)), ("<", upper)]);
    }
    let (operator, text) = [">=", "<=", ">", "<", "="]
        .iter()
        .find_map(|operator| token.strip_prefix(operator).map(|text| (*operator, text)))
        .unwrap_or(("=", token));
    Some(vec![(operator, parts(text)?)])
}

/// Whether `version` satisfies a range, as the compiler reads `typesVersions` keys: `*`, comparators (`>=5.0 <6`),
/// caret and tilde ranges (`^5.4`, `~5.9`), hyphen ranges (`5.0 - 5.9`) and alternatives (`<4.8 || >=5`).
pub(super) fn in_range(range: &str, version: [u32; 3]) -> bool {
    range.split("||").any(|alternative| {
        let alternative = alternative.trim();
        let tokens: Vec<String> = match alternative.split_once(" - ") {
            Some((low, high)) => vec![format!(">={}", low.trim()), format!("<={}", high.trim())],
            None => alternative.split_whitespace().map(str::to_owned).collect(),
        };
        tokens.iter().all(|token| {
            comparators(token).is_some_and(|list| {
                list.iter().all(|(operator, bounds)| {
                    let order = bounds
                        .iter()
                        .zip(version)
                        .find_map(|(bound, part)| bound.map(|bound| part.cmp(&bound)).filter(|order| order.is_ne()))
                        .unwrap_or(std::cmp::Ordering::Equal);
                    match *operator {
                        ">=" => order.is_ge(),
                        ">" => order.is_gt(),
                        "<=" => order.is_le(),
                        "<" => order.is_lt(),
                        _ => order.is_eq(),
                    }
                })
            })
        })
    })
}

/// The package-relative paths `typesVersions` maps `subpath` to for a compiler at `version`; the root subpath is the
/// package's `types` (or `typings`) file.
pub(super) fn targets(manifest: &Value, tables: &Tables, subpath: &str, version: [u32; 3]) -> Vec<String> {
    let Some(paths) = tables
        .0
        .iter()
        .find(|(range, _)| in_range(range, version))
        .and_then(|(_, paths)| paths.as_object())
    else {
        return Vec::new();
    };
    let declared = ["types", "typings"].iter().find_map(|field| manifest[*field].as_str());
    let request = if subpath == "." {
        let declared = declared.unwrap_or("index.d.ts");
        declared.strip_prefix("./").unwrap_or(declared)
    } else {
        subpath.strip_prefix("./").unwrap_or(subpath)
    };
    let mut best: Option<(&Value, &str, usize)> = None;
    for (pattern, mapped) in paths {
        match pattern.split_once('*') {
            None if pattern == request => {
                best = Some((mapped, "", usize::MAX));
                break;
            }
            Some((head, tail))
                if !tail.contains('*')
                    && request.len() >= head.len() + tail.len()
                    && request.starts_with(head)
                    && request.ends_with(tail)
                    && best.is_none_or(|(_, _, prefix)| head.len() > prefix) =>
            {
                best = Some((mapped, &request[head.len()..request.len() - tail.len()], head.len()));
            }
            _ => {}
        }
    }
    let Some((mapped, star, _)) = best else {
        return Vec::new();
    };
    mapped
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|target| target.replace('*', star))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges_read_as_the_compiler_reads_them() {
        assert!(in_range("*", [5, 9, 3]));
        assert!(in_range(">=5.0", [5, 9, 3]));
        assert!(!in_range("<5.0", [5, 9, 3]));
        assert!(in_range("<4.8 || >=5", [5, 0, 0]));
        assert!(in_range(">=5.4 <6", [5, 9, 3]) && !in_range(">=5.4 <6", [6, 0, 0]));
        assert!(in_range("^5.0", [5, 9, 3]) && !in_range("^5.0", [6, 0, 0]) && !in_range("^5.4", [5, 3, 0]));
        assert!(in_range("~5.9", [5, 9, 3]) && !in_range("~5.9", [5, 10, 0]));
        assert!(in_range("5.0 - 5.9", [5, 4, 0]) && !in_range("5.0 - 5.9", [6, 0, 0]));
    }

    #[test]
    fn the_first_applicable_table_and_its_best_key_map_a_subpath() {
        let text = r#"{"types": "./index.d.ts", "typesVersions": {
            "<5.0": {"*": ["legacy/*"]},
            "*": {"*": ["wrong/*"], "client/*": ["src/client/*"], "index.d.ts": ["src/index.ts"]}
        }}"#;
        let (manifest, tables): (Value, Tables) = (serde_json::from_str(text).unwrap(), Tables::of(text.as_bytes()));
        assert_eq!(targets(&manifest, &tables, ".", [5, 9, 3]), ["src/index.ts"]);
        assert_eq!(targets(&manifest, &tables, "./client/http", [5, 9, 3]), ["src/client/http"]);
        assert_eq!(targets(&manifest, &tables, "./other", [4, 9, 0]), ["legacy/other"]);
    }
}
