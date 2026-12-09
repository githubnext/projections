//! Which changes only moved versions, as a dependency or action bump does. A sweep marks those cells
//! `versionOnly`, and they don't count when projections are ranked ([`super::signal`]); extractions, comparisons and
//! pictures are the same either way. Only a projection whose definition names its version attributes
//! (`presentation.versionAttributes`, see [`attributes`]) can be version-only, and only in those attributes: any other
//! projection, a custom one whose items carry versions it shows included, counts every change.

use serde_json::Value;

/// The data attributes a definition says hold only versions (`presentation.versionAttributes`): none, so never
/// version-only, when it doesn't say. `projections explore` writes them into the built-in dependency and GitHub
/// Actions projections it proposes (`VERSION_ATTRIBUTES` in packages/extractors/catalog/src/lib.rs).
pub(super) fn attributes(definition: &Value) -> Vec<&str> {
    definition["presentation"]["versionAttributes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Entity kinds a dependency graph starts from besides workspace members: projects and their target frameworks,
/// and Swift packages' targets and products. Keep with the dependencies renderer's (`rootKinds` in
/// packages/renderers/graph/src/dependencies/kinds.ts).
const ROOT_KINDS: &[&str] = &["project", "target-framework", "target", "product"];
/// Relationship kinds that record membership rather than a dependency: NuGet's `resolved`.
const MEMBERSHIP_KINDS: &[&str] = &["resolved"];
/// What each version in a version attribute's value masks to, and what a whole [`requirement`] does.
const VERSION_MASK: &str = "<version>";
/// The attribute an entry of a list tallies with: how many of the same thing the entry stands for, as each of
/// github-actions-jobs' `steps.actions` counts the steps that use one action at one ref. See [`merge_tallied`].
const TALLY_ATTRIBUTE: &str = "count";
/// What a requirement writes around its versions, besides spaces: comparisons (`>=`, `~>`, `^`, `!=`), wildcards
/// (`1.2.*`), lists and alternatives (`, `, `||`) and ranges (`1.0 - 2.0`, `1.0..<2.0`, `[1.0,2.0)`).
const REQUIREMENT_SYNTAX: &[char] = &['<', '>', '=', '!', '~', '^', '*', ',', '|', '-', '.', '(', ')', '[', ']'];
/// npm's wildcards for a version's component (`2.x`, `1.2.X`): requirement syntax only right after a component's `.`.
const COMPONENT_WILDCARDS: &[char] = &['x', 'X'];

/// Whether every change a comparison found only moved versions, as a dependency or action bump does (`v4` to `v5`,
/// `1.2.3` to `1.3.0`, one pinned commit to another), in a projection whose version `attributes` these are.
///
/// Every modified item must be the same once the versions in those attributes are masked, a requirement's whole (see
/// [`requirement`]), and its label too where the label is one of their values, as a dependency's declared range is,
/// and tallied entries that masking makes the same are merged (see [`merge_tallied`]). In a dependency graph (one with
/// roots: workspace members, projects, frameworks or targets), packages installed only transitively and the
/// dependencies between them may also be added or removed, as a lockfile's churn adds and drops them; but a direct
/// dependency (one a root declares, even one nothing uses) added or removed, or a root added, removed or changed other
/// than in its versions, is a real change.
pub(super) fn version_only(attributes: &[&str], comparison: &Value, before: &Value, after: &Value) -> bool {
    let Some(changes) = comparison["comparison"]["changes"]
        .as_array()
        .filter(|changes| !changes.is_empty() && !attributes.is_empty())
    else {
        return false;
    };
    changes.iter().all(|change| {
        let old = item(before, change, "before");
        let new = item(after, change, "after");
        match change["status"].as_str() {
            Some("modified") => matches!(
                (old, new),
                (Some(old), Some(new)) if masked(attributes, old) == masked(attributes, new)
            ),
            Some("added") => new.is_some_and(|new| transitive(after, change["collection"].as_str(), new)),
            Some("removed") => old.is_some_and(|old| transitive(before, change["collection"].as_str(), old)),
            _ => false,
        }
    })
}

/// A changed item on one side of a comparison.
fn item<'a>(document: &'a Value, change: &Value, side: &str) -> Option<&'a Value> {
    let id = change[side][0].as_str()?;
    let collection = change["collection"].as_str()?;
    document["extraction"][collection].as_array()?.iter().find(|item| item["id"] == id)
}

/// Whether a dependency graph's entity is a root: a workspace member, or a project, framework or target.
fn root(entity: &Value) -> bool {
    entity["data"]["workspaceMember"] == true || entity["kind"].as_str().is_some_and(|kind| ROOT_KINDS.contains(&kind))
}

/// Whether a dependency graph's item is only transitive: a package only other packages need (see [`indirect`]), or a
/// dependency (or membership) that no root declares. Never, in an extraction without roots: that isn't a dependency
/// graph.
fn transitive(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    let entities = document["extraction"]["entities"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !entities.iter().any(root) {
        return false;
    }
    match collection {
        Some("entities") => !root(item) && indirect(document, entities, item),
        Some("relationships") => membership(item) || from(entities, item).is_some_and(|from| !root(from)),
        _ => false,
    }
}

/// Whether a dependency graph's package is one only other packages need: its extractor marks it transitive
/// (`data.transitive`, as Swift's does a pin no manifest declares), or another package depends on it, or a root only
/// lists it as resolved. A package nothing reaches, such as one a Swift manifest declares but no target uses, was
/// declared directly.
fn indirect(document: &Value, entities: &[Value], package: &Value) -> bool {
    package["data"]["transitive"] == true
        || document["extraction"]["relationships"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|relationship| relationship["to"] == package["id"])
            .any(|relationship| membership(relationship) || from(entities, relationship).is_some_and(|from| !root(from)))
}

/// Whether a relationship records membership rather than a dependency.
fn membership(relationship: &Value) -> bool {
    relationship["kind"].as_str().is_some_and(|kind| MEMBERSHIP_KINDS.contains(&kind))
}

/// The entity a relationship starts from.
fn from<'a>(entities: &'a [Value], relationship: &Value) -> Option<&'a Value> {
    entities.iter().find(|entity| entity["id"] == relationship["from"])
}

/// An item with the versions in its version attributes masked (and its label, where its label is one of their
/// values), the tallied entries that masking makes the same merged, and its evidence left out.
fn masked(attributes: &[&str], item: &Value) -> Value {
    let mut item = item.clone();
    let Some(fields) = item.as_object_mut() else {
        return item;
    };
    fields.remove("evidence");
    let label = fields.get("label").cloned();
    if label.as_ref().is_some_and(|label| {
        label.is_string()
            && attributes
                .iter()
                .any(|key| fields.get("data").is_some_and(|data| data[*key] == *label))
    }) {
        fields.insert("label".to_owned(), mask(&fields["label"]));
    }
    if let Some(data) = fields.get_mut("data") {
        mask_attributes(attributes, data);
        merge_tallied(data);
    }
    item
}

/// Merges, at any depth, the entries of a list that tally with a whole-number [`TALLY_ATTRIBUTE`] and are otherwise
/// the same, into the first of them with their tallies added up. An extractor that tallies keeps one entry for each
/// version, so once versions are masked, entries that differed only in their versions are one thing used that many
/// times: a bump that unifies them (`actions/cache` at `v5` once and `v6` twice, to `v6` three times) or splits them
/// moves only versions, while one that adds or drops a use changes the tally. Entries without a tally are left as
/// they are.
fn merge_tallied(value: &mut Value) {
    match value {
        Value::Object(fields) => fields.values_mut().for_each(merge_tallied),
        Value::Array(items) => {
            items.iter_mut().for_each(merge_tallied);
            let mut merged: Vec<Value> = Vec::with_capacity(items.len());
            for item in items.drain(..) {
                let same = tally(&item).and_then(|added| {
                    let index = merged
                        .iter()
                        .position(|kept| tally(kept).is_some() && untallied(kept) == untallied(&item))?;
                    Some((index, added))
                });
                match same {
                    Some((index, added)) => {
                        let total = tally(&merged[index]).unwrap_or_default() + added;
                        merged[index][TALLY_ATTRIBUTE] = Value::from(total);
                    }
                    None => merged.push(item),
                }
            }
            *items = merged;
        }
        _ => {}
    }
}

/// A list entry's [`TALLY_ATTRIBUTE`], if it has a whole-number one.
fn tally(entry: &Value) -> Option<u64> {
    entry.get(TALLY_ATTRIBUTE)?.as_u64()
}

/// A tallied list entry without its [`TALLY_ATTRIBUTE`].
fn untallied(entry: &Value) -> Value {
    let mut entry = entry.clone();
    if let Some(fields) = entry.as_object_mut() {
        fields.remove(TALLY_ATTRIBUTE);
    }
    entry
}

/// Masks every version attribute's value, at any depth.
fn mask_attributes(attributes: &[&str], value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                if attributes.contains(&key.as_str()) {
                    *value = mask(value);
                } else {
                    mask_attributes(attributes, value);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| mask_attributes(attributes, item)),
        _ => {}
    }
}

/// What may follow a version's release number: Ruby's patchlevel (`p34`), and PEP 440's pre-release, post-release and
/// development release (`b0`, `rc1`, `.post1`, `.dev2`).
const RELEASE_SUFFIX: &str = r"(?:p\d+|[_.]?(?:a|b|c|rc|alpha|beta|pre|preview)\d+)?(?:[_.]?post\d+)?(?:[_.]?dev\d+)?";

/// A version anywhere in a version attribute's value. A commit or digest only as a whole value or after `@` (a pinned
/// action or image), not any hash in text. A version may name Go's toolchain, a prerelease's too (`go1.24.2`,
/// `go1.24rc1`), carry a Python epoch (`1!2.0`) or a [`RELEASE_SUFFIX`] (`3.4.4p34`, `0.65b0`), and like SemVer a
/// local or build suffix (`+cu121`). Anything after a `-` is SemVer's whole pre-release (`-beta1.1`), not PEP 440's. It
/// needs a `.` or `v`, since a bare integer in text needn't be a version.
static VERSION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(&format!(
        r"^[0-9a-f]{{40}}$|^[0-9a-f]{{64}}$|@(?:sha256:)?[0-9a-f]{{40,64}}\b|\b(?:go)?v?(?:\d+!)?\d+(?:\.\d+)+{RELEASE_SUFFIX}(?:[-+][0-9A-Za-z._-]+)?|\bv\d+\b"
    ))
    .expect("a valid pattern")
});

/// A PEP 440 local version label (`+cpu`, `+cu121`, `+ubuntu-1`), which may follow a bare integer version.
const LOCAL_SUFFIX: &str = r"(?:\+[0-9A-Za-z._-]+)?";

/// A bare integer version, with any [`RELEASE_SUFFIX`] and [`LOCAL_SUFFIX`] (`2`, `2a0`, `2rc1`, `2dev0`, `2+cpu`): a
/// version only within a [`requirement`], where nothing but versions has digits.
static INTEGER_VERSION: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(&format!(r"\b\d+{RELEASE_SUFFIX}{LOCAL_SUFFIX}")).expect("a valid pattern"));

/// A version attribute's value with every [`VERSION`] in it masked, and a [`requirement`] masked whole.
fn mask(value: &Value) -> Value {
    match value {
        Value::String(text) => {
            let masked = VERSION.replace_all(text, VERSION_MASK);
            if requirement(&masked) {
                Value::String(VERSION_MASK.to_owned())
            } else {
                Value::String(masked.into_owned())
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, value)| (key.clone(), mask(value))).collect()),
        other => other.clone(),
    }
}

/// Whether a value, its versions masked, is a requirement: versions and nothing else but the [`REQUIREMENT_SYNTAX`]
/// around them, as `~> 0.1, >= 0.1.14`, `>=1.2.0 <3.0.0 || ^4.0.0` or `1.0.0..<2.0.0` are. A bump moves a
/// requirement's bounds and may add or drop one, as a gem's requirement on another gains `>= 0.1.14` in a lockfile
/// when the gem moves, so a requirement masks whole, as a single version does: masking only its versions would leave
/// the bounds it has, and count one gained or dropped as a change. Within a requirement an [`INTEGER_VERSION`] is a
/// version too (`>= 1.6, < 2`, `^1`, `<2a0`, Cargo's `1`), and so is a version with a wildcard component (`<2.x`, see
/// [`COMPONENT_WILDCARDS`]). A value with no version (`*`), or with anything else in it (`workspace:^1.0`,
/// `node:20.1.0`), isn't one, and keeps all but its versions.
fn requirement(masked: &str) -> bool {
    let masked = INTEGER_VERSION.replace_all(masked, VERSION_MASK);
    let mut around = masked.split(VERSION_MASK);
    masked.contains(VERSION_MASK)
        && around.all(|text| {
            let previous = std::iter::once(None).chain(text.chars().map(Some));
            previous.zip(text.chars()).all(|(previous, character)| syntax(previous, character))
        })
}

/// Whether `character`, after `previous` (none at the start of the text between two versions), is what a
/// [`requirement`] writes around its versions: a space, [`REQUIREMENT_SYNTAX`], or one of the [`COMPONENT_WILDCARDS`]
/// right after a component's `.`.
fn syntax(previous: Option<char>, character: char) -> bool {
    character.is_whitespace()
        || REQUIREMENT_SYNTAX.contains(&character)
        || (previous == Some('.') && COMPONENT_WILDCARDS.contains(&character))
}
