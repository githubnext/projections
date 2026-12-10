//! A requirement declared where there was none, which only gains a bound: see [`unbounded`].

use super::{VERSION_MASK, Versions};
use serde_json::Value;

/// A modified item's two sides with a requirement one side declares and the other doesn't taken as a bound gained or
/// dropped: in a dependency graph, a declaration without a requirement accepts any version, as Bundler's lockfile
/// writes `prism` until a release of the gem that needs it declares `prism (>= 0.28)`. So where one side's version
/// attribute (on its data's top level) is a version or requirement (masked whole, see [`super::requirement`]) and the other
/// side has none, the other side is given it, and its label too where it had none and that is the other side's.
pub(super) fn unbounded(versions: &Versions, mut old: Value, mut new: Value) -> (Value, Value) {
    if versions.requirements {
        bound(versions, &mut old, &new);
        bound(versions, &mut new, &old);
    }
    (old, new)
}

/// [`unbounded`]'s step for one side: gives `item` each requirement `other` declares where it declares none.
fn bound(versions: &Versions, item: &mut Value, other: &Value) {
    for key in versions.attributes {
        let Some(requirement) = other["data"].get(*key).filter(|value| versions.mask(value) == VERSION_MASK) else {
            continue;
        };
        if item.get("data").is_some_and(|data| !data.is_object() || data.get(*key).is_some()) {
            continue;
        }
        let Some(fields) = item.as_object_mut() else {
            return;
        };
        if !fields.contains_key("label") && other["label"] == *requirement {
            fields.insert("label".to_owned(), requirement.clone());
        }
        let data = fields.entry("data").or_insert_with(|| Value::Object(serde_json::Map::new()));
        data[*key] = requirement.clone();
    }
}
