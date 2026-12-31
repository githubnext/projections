//! How a generated message says what relates two entities: the catalog's relation messages select their words by the
//! relationship kind (`depends on`, `imports`, `depends on … in development`), so a violation reads as a sentence. A
//! kind the catalog doesn't word is named as it is: `is related to `b` by `calls-into``.

/// The relationship kinds built-in extractors write, each with the kind that says its verb plainly: kinds that share
/// one (`dependencies` and `devDependencies`, "depends on") say it plainly together. The catalog's relation messages
/// have a variant for each.
const RELATIONS: &[(&str, &str)] = &[
    ("dependencies", "dependencies"),
    ("depends", "dependencies"),
    ("depends-on", "dependencies"),
    ("depends_on", "dependencies"),
    ("dependsOn", "dependencies"),
    ("dependency", "dependencies"),
    ("requires", "requires"),
    ("devDependencies", "dependencies"),
    ("dev-dependencies", "dependencies"),
    ("peerDependencies", "dependencies"),
    ("optionalDependencies", "optionalDependencies"),
    ("build-dependencies", "dependencies"),
    ("imports", "imports"),
    ("import", "imports"),
    ("calls", "calls"),
    ("invokes", "invokes"),
    ("uses", "uses"),
    ("references", "references"),
    ("contains", "contains"),
    ("extends", "extends"),
    ("implements", "implements"),
    ("injects", "injects"),
    ("reads", "reads"),
    ("writes", "writes"),
];

/// The kind that says `kind`'s verb plainly, when the table knows it.
fn plain(kind: &str) -> Option<&'static str> {
    RELATIONS.iter().find(|(name, _)| *name == kind).map(|(_, plain)| *plain)
}

/// The kind a relation message selects its words by (its `kind` argument), for relationships of `kinds` (sorted,
/// distinct): the only kind, as it is; for several that share a verb (a dependency in production and in
/// development), the kind that says it plainly; for several that say different things, or one the table doesn't
/// know, none (`""`), so the message names them all (`kinds`).
pub(super) fn worded_kind(kinds: &[&str]) -> String {
    let plains: Vec<Option<&str>> = kinds.iter().map(|kind| plain(kind)).collect();
    match (kinds, plains.first()) {
        ([only], _) => (*only).to_owned(),
        (_, Some(Some(first))) if plains.iter().all(|plain| plain == &Some(*first)) => (*first).to_owned(),
        _ => String::new(),
    }
}

/// A rule's description as the sentence that explains a violation, ending as a sentence does.
pub(super) fn explanation(description: &str) -> String {
    let text = description.trim();
    if text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

#[cfg(test)]
pub(super) fn kinds() -> impl Iterator<Item = &'static str> {
    RELATIONS.iter().map(|(kind, _)| *kind)
}

#[cfg(test)]
mod tests {
    use super::{explanation, worded_kind};

    #[test]
    fn a_relation_is_worded_by_its_only_kind_or_the_plain_kind_its_kinds_share() {
        assert_eq!(worded_kind(&["devDependencies"]), "devDependencies");
        assert_eq!(worded_kind(&["wires"]), "wires");
        // Kinds that share a verb say it once, plainly.
        assert_eq!(worded_kind(&["dependencies", "devDependencies"]), "dependencies");
        assert_eq!(worded_kind(&["dev-dependencies", "devDependencies"]), "dependencies");
        // Kinds that say different things, or one without a verb, are named.
        assert_eq!(worded_kind(&["calls", "imports"]), "");
        assert_eq!(worded_kind(&["calls", "wires"]), "");
        assert_eq!(explanation(" Layers "), "Layers.");
        assert_eq!(explanation("Why?"), "Why?");
    }
}
