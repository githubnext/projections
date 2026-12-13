//! The comparison modes, in the order hosts offer them, and their labels. The
//! order is the renderer manifest schema's (`comparisonModes` in
//! `packages/schemas/src/constants.ts`), read from the generated schema, so the
//! agent's mode lines list them as the toolbar does.

use std::sync::LazyLock;

use serde_json::{Value, json};

const RENDERER_SCHEMA: &str = include_str!("../../../schemas/schemas/renderer/v0.json");

/// Each mode's label, as hosts show it (`comparisonModes` in `packages/host/core/src/modes.ts`).
const LABELS: [(&str, &str); 4] = [
    ("diff", "Diff"),
    ("side-by-side", "Side by side"),
    ("animated", "Animated"),
    ("swipe", "Swipe"),
];

static ORDER: LazyLock<Vec<String>> = LazyLock::new(|| {
    let schema: Value = serde_json::from_str(RENDERER_SCHEMA).expect("the renderer schema is JSON");
    schema["properties"]["comparisonModes"]["items"]["enum"]
        .as_array()
        .expect("the renderer schema lists the comparison modes")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
});

/// The comparison modes' IDs, in the order hosts offer them.
pub fn ids() -> impl Iterator<Item = &'static str> {
    ORDER.iter().map(String::as_str)
}

/// Whether `mode` is a comparison mode.
pub fn known(mode: &str) -> bool {
    ids().any(|id| id == mode)
}

/// A mode's label: `Side by side`; the ID itself for one this list doesn't know.
pub fn label(mode: &str) -> &str {
    LABELS.iter().find(|(id, _)| *id == mode).map_or(mode, |(_, label)| label)
}

/// `modes` (any order, unknown ones dropped) in the order hosts offer them.
pub fn ordered<'a>(modes: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let given: Vec<&str> = modes.into_iter().collect();
    ids().filter(|id| given.contains(id)).collect()
}

/// Every mode, in order, with its label: `[{id, label}]`.
pub fn described() -> Value {
    Value::Array(ids().map(|id| json!({"id": id, "label": label(id)})).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_follow_the_schema_order_and_each_has_a_label() {
        assert_eq!(ids().collect::<Vec<_>>(), ["diff", "side-by-side", "animated", "swipe"]);
        assert!(ids().all(|id| LABELS.iter().any(|(known, _)| *known == id)));
        assert_eq!(ordered(["animated", "diff", "nope"]), ["diff", "animated"]);
        assert_eq!(label("side-by-side"), "Side by side");
    }
}
