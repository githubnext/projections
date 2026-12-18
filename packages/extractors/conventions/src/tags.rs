//! Documentation tags: where database built-ins whose schema language has no attributes of a team's own find its
//! conventions. A documentation line that starts with `@` and a name is a tag (`@pii`, `@owner payments`); the text
//! after the name is its value. Prisma keeps `///` comments with what they document; a TypeScript schema keeps JSDoc.

use serde_json::Value;
use std::collections::BTreeMap;

/// An item's documentation tags: each tag's name and its text, without the `@`. A tag without text has an empty one;
/// a tag written twice keeps its first.
pub type Tags = BTreeMap<String, String>;

/// The tags in an item's documentation lines (without their comment markers).
pub fn tags(docs: &[String]) -> Tags {
    let mut tags = Tags::new();
    for line in docs {
        let Some(rest) = line.trim().strip_prefix('@') else {
            continue;
        };
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (name, text) = rest.split_at(end);
        if !crate::identifier(name) {
            continue;
        }
        tags.entry(name.to_owned()).or_insert_with(|| text.trim().to_owned());
    }
    tags
}

/// The value a tag gives a field: `true` for a tag without text, its text otherwise, nothing without the tag.
pub fn value(tags: &Tags, tag: &str) -> Option<Value> {
    tags.get(tag).map(|text| match text.as_str() {
        "" => Value::Bool(true),
        text => Value::String(text.to_owned()),
    })
}

/// The tags as the JSON object hooks see: `{"pii": "", "owner": "payments"}`.
pub fn json(tags: &Tags) -> Value {
    Value::Object(
        tags.iter()
            .map(|(name, text)| (name.clone(), Value::String(text.clone())))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn a_line_that_starts_with_a_tag_is_one() {
        let found = tags(&lines(&[
            "A customer of the shop.",
            "@audited",
            "  @owner   payments team  ",
            "@owner billing",
            "Mail @pii, not a tag",
            "@ spaced",
            "@1st",
        ]));
        assert_eq!(json(&found), json!({"audited": "", "owner": "payments team"}));
        assert_eq!(value(&found, "audited"), Some(json!(true)));
        assert_eq!(value(&found, "owner"), Some(json!("payments team")));
        assert_eq!(value(&found, "pii"), None);
    }
}
