//! Text that restates a version attribute's value, as a constant's signature restates its `value`: see [`restated`].

use super::super::constants::{GO_SHORTENED, GO_SHOWN_RUNES};
use super::{VERSION, VERSION_MASK, Versions};
use serde_json::Value;

/// The ways an item's other text may restate the version-shaped values of its version attributes, at any depth: as
/// a public API constant's signature restates its value (`const CLIVersion = "v0.19.3"`, its `value` being
/// `"v0.19.3"`), so that text, compared through the value itself, masks where it restates it, and the rest of the
/// text still counts. Each value whole, and as Go shows a long string constant (see [`go_shortened`]); longest first,
/// so a value is masked before a shorter one inside it. Only values with a [`VERSION`] in them, so a number that
/// isn't one (`3`) masks nothing.
pub(super) fn restated(versions: &Versions, item: &Value) -> Vec<String> {
    let mut values = vec![];
    collect_values(versions.attributes, &item["data"], &mut values);
    let mut restated: Vec<String> = values
        .into_iter()
        .filter(|value| VERSION.is_match(value))
        .flat_map(|value| go_shortened(&value).into_iter().chain([value]))
        .collect();
    restated.sort_by_key(|value| std::cmp::Reverse(value.len()));
    restated.dedup();
    restated
}

/// The string values of every version attribute in `value`, at any depth.
fn collect_values(attributes: &[&str], value: &Value, values: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match value.as_str() {
                    Some(text) if attributes.contains(&key.as_str()) => values.push(text.to_owned()),
                    _ => collect_values(attributes, value, values),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_values(attributes, item, values)),
        _ => {}
    }
}

/// A quoted string constant as Go's `go/constant` shows it (`Value.String`, which signatures use) when it's longer
/// than [`GO_SHOWN_RUNES`]: its first runes, then [`GO_SHORTENED`], so it fits. None for a shorter one, shown whole.
fn go_shortened(value: &str) -> Option<String> {
    let kept = GO_SHOWN_RUNES - GO_SHORTENED.chars().count();
    (value.chars().count() > GO_SHOWN_RUNES).then(|| value.chars().take(kept).chain(GO_SHORTENED.chars()).collect())
}

/// Masks each of the `restated` values (see [`restated`]) in every string of `value` outside its version attributes,
/// which [`Versions::mask_attributes`] masks.
pub(super) fn restate(versions: &Versions, value: &mut Value, restated: &[String]) {
    match value {
        Value::String(text) => {
            for restatement in restated {
                if text.contains(restatement.as_str()) {
                    *text = text.replace(restatement.as_str(), VERSION_MASK);
                }
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                if !versions.attributes.contains(&key.as_str()) {
                    restate(versions, value, restated);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| restate(versions, item, restated)),
        _ => {}
    }
}
