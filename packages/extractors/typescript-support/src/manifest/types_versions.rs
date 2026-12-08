//! What `package.json` `typesVersions` maps a public subpath to, as the compiler reads it (`versions.ts`): the first
//! table whose range the compiler's version satisfies, an exact key before a pattern, and of patterns the one with the
//! longest prefix.

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;

use super::constants::{DEFAULT_TYPES, OPERATORS, RELATIVE_PREFIX, ROOT_SUBPATH};

/// A compiler version as `[major, minor, patch]`.
pub type Version = [u32; 3];

/// The fields of a manifest `typesVersions` reads: its tables in the order it writes them, which decides which
/// applies, and the `types` (or `typings`) file the root subpath stands for.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct TypesVersions {
    types: Option<Value>,
    typings: Option<Value>,
    #[serde(rename = "typesVersions")]
    tables: Tables,
}

/// `typesVersions` tables in order.
#[derive(Debug, Default)]
struct Tables(Vec<(String, Value)>);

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

impl TypesVersions {
    /// What the manifest `text` declares; nothing when it declares no tables or isn't JSON.
    pub fn of(text: &[u8]) -> Self {
        serde_json::from_slice(text).unwrap_or_default()
    }

    /// The package-relative paths `typesVersions` maps `subpath` to for a compiler at `version`: the root subpath stands
    /// for the package's `types` (or `typings`) file, else `index.d.ts`.
    pub fn targets(&self, subpath: &str, version: Version) -> Vec<String> {
        let Some(paths) = self
            .tables
            .0
            .iter()
            .find(|(range, _)| in_range(range, version))
            .and_then(|(_, paths)| paths.as_object())
        else {
            return Vec::new();
        };
        let request = self.request(subpath);
        let mut best: Option<(&[Value], &str, usize)> = None;
        // A key whose value isn't a list maps nothing, and the compiler looks on.
        for (pattern, mapped) in paths.iter().filter_map(|(pattern, mapped)| Some((pattern, mapped.as_array()?))) {
            match pattern.split_once('*') {
                None if *pattern == request => {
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
            .iter()
            .filter_map(Value::as_str)
            .map(|target| target.replace('*', star))
            .collect()
    }

    /// The key `subpath` is looked up as: the `types` (or `typings`) file for the root, which must be a string to count,
    /// or the subpath without its `./`.
    fn request(&self, subpath: &str) -> String {
        if subpath != ROOT_SUBPATH {
            return subpath.strip_prefix(RELATIVE_PREFIX).unwrap_or(subpath).to_owned();
        }
        let declared = self.types.as_ref().or(self.typings.as_ref()).and_then(Value::as_str);
        let declared = declared.unwrap_or(DEFAULT_TYPES);
        declared.strip_prefix(RELATIVE_PREFIX).unwrap_or(declared).to_owned()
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

/// A version's text (`5.9.3`, `5.4`) as a [`Version`], missing parts zero; `None` when it isn't one.
pub fn version(text: &str) -> Option<Version> {
    parts(text).map(|parts| parts.map(|part| part.unwrap_or(0)))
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
        return Some(vec![(">=", filled(lower)), ("<", caret_upper(lower))]);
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
    let (operator, text) = OPERATORS
        .iter()
        .find_map(|operator| token.strip_prefix(operator).map(|text| (*operator, text)))
        .unwrap_or(("=", token));
    Some(vec![(operator, parts(text)?)])
}

/// The exclusive upper bound of a caret range: the next version that changes its first nonzero part, of those given.
fn caret_upper(lower: [Option<u32>; 3]) -> [Option<u32>; 3] {
    let [major, minor, patch] = lower.map(|part| part.unwrap_or(0));
    match (major, lower[1], minor) {
        (0, Some(_), 0) if lower[2].is_some() => [Some(0), Some(0), Some(patch + 1)],
        (0, Some(_), _) => [Some(0), Some(minor + 1), Some(0)],
        _ => [Some(major + 1), Some(0), Some(0)],
    }
}

/// Whether `version` satisfies a range, as the compiler reads `typesVersions` keys: `*`, comparators (`>=5.0 <6`),
/// caret and tilde ranges (`^5.4`, `~5.9`), hyphen ranges (`5.0 - 5.9`) and alternatives (`<4.8 || >=5`).
pub fn in_range(range: &str, version: Version) -> bool {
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
