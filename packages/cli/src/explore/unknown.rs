//! Projection IDs that name nothing here, and what each most likely meant: `-p github-actions-jobs` names the
//! extractor, where the projection is `github-actions-jobs-ci`.

use anyhow::{Result, bail};
use serde_json::Value;

/// The fewest edits within which an ID is near enough another to suggest it, however short.
const MIN_EDITS: usize = 2;
/// A longer ID is near enough within a third of its length in edits.
const EDITS_PER_LENGTH: usize = 3;
/// The most projections a suggestion names before it only counts the rest.
const MAX_SUGGESTED: usize = 3;

/// Fails naming each of the `-p` IDs `ids` that is none of `known`'s (the definitions a sweep can try: those the
/// working tree defines, validly or not, explore's candidates and the built-in defaults), each with what it most
/// likely meant. Without it, a sweep of only unknown IDs extracted nothing, so it exited 0 as one whose every
/// projection needs `--trust` does.
pub fn require_known(ids: &[String], known: &[&Value]) -> Result<()> {
    let unknown: Vec<String> = ids
        .iter()
        .filter(|id| !known.iter().any(|item| item["id"] == id.as_str()))
        .map(|id| {
            // A deprecated built-in name is never proposed: say what replaced it.
            if let Some(warning) = crate::extractors::deprecation(id) {
                return format!("{id} isn't one explore proposes: {warning}");
            }
            let meant = did_you_mean(id, known).map(|meant| format!("; {meant}")).unwrap_or_default();
            format!("{id} is neither a projection this repository defines nor one explore proposes for it{meant}")
        })
        .collect();
    if !unknown.is_empty() {
        bail!(
            "{}\nSee the defined projections with `projections list`, and the candidates with `projections explore --list`",
            unknown.join("\n")
        );
    }
    Ok(())
}

/// A "did you mean" for `id`, which names none of `known` (definitions or candidates, each with its `id` and
/// `extractor`): the projections of the built-in extractor `id` names, nearest first, else the nearest ID within a few
/// edits; `None` when nothing is near.
pub fn did_you_mean(id: &str, known: &[&Value]) -> Option<String> {
    let mut of_extractor: Vec<&str> = known
        .iter()
        .filter(|item| item["extractor"] == id)
        .filter_map(|item| item["id"].as_str())
        .collect();
    of_extractor.sort_by_key(|other| (distance(id, other), *other));
    of_extractor.dedup();
    if !of_extractor.is_empty() {
        return Some(named(id, &of_extractor));
    }
    known
        .iter()
        .filter_map(|item| item["id"].as_str())
        .map(|other| (distance(id, other), other))
        .filter(|(edits, other)| *edits <= MIN_EDITS.max(other.chars().count() / EDITS_PER_LENGTH))
        .min()
        .map(|(_, other)| format!("did you mean `{other}`?"))
}

/// The question naming `suggested`, the projections of the extractor `extractor`: each of a few, else the nearest and
/// how many more.
fn named(extractor: &str, suggested: &[&str]) -> String {
    let quoted: Vec<String> = suggested.iter().take(MAX_SUGGESTED).map(|id| format!("`{id}`")).collect();
    let (last, first) = quoted.split_last().expect("at least one projection");
    if suggested.len() > MAX_SUGGESTED {
        return format!(
            "did you mean {}, {last} or another of the {} {extractor} projections?",
            first.join(", "),
            suggested.len()
        );
    }
    match first {
        [] => format!("did you mean {last}?"),
        _ => format!("did you mean {} or {last}?", first.join(", ")),
    }
}

/// The Levenshtein distance between `a` and `b`, in characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != *cb)).min(row[j] + 1).min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn known(items: &[(&str, &str)]) -> Vec<Value> {
        items
            .iter()
            .map(|(id, extractor)| json!({"id": id, "extractor": extractor}))
            .collect()
    }

    fn suggest(id: &str, items: &[Value]) -> Option<String> {
        did_you_mean(id, &items.iter().collect::<Vec<_>>())
    }

    #[test]
    fn an_extractor_id_suggests_its_projections_nearest_first() {
        let items = known(&[
            ("deps", "workspace-dependencies"),
            ("github-actions-jobs-release", "github-actions-jobs"),
            ("github-actions-jobs-ci", "github-actions-jobs"),
        ]);
        assert_eq!(
            suggest("github-actions-jobs", &items).as_deref(),
            Some("did you mean `github-actions-jobs-ci` or `github-actions-jobs-release`?")
        );
        let one = known(&[("github-actions-jobs-ci", "github-actions-jobs")]);
        assert_eq!(
            suggest("github-actions-jobs", &one).as_deref(),
            Some("did you mean `github-actions-jobs-ci`?")
        );
    }

    #[test]
    fn many_projections_of_an_extractor_are_counted_past_the_first_few() {
        let items = known(&[
            ("github-actions-jobs-w1", "github-actions-jobs"),
            ("github-actions-jobs-w2", "github-actions-jobs"),
            ("github-actions-jobs-w3", "github-actions-jobs"),
            ("github-actions-jobs-w4", "github-actions-jobs"),
        ]);
        assert_eq!(
            suggest("github-actions-jobs", &items).as_deref(),
            Some(
                "did you mean `github-actions-jobs-w1`, `github-actions-jobs-w2`, `github-actions-jobs-w3` or another of the 4 github-actions-jobs projections?"
            )
        );
    }

    #[test]
    fn a_near_id_is_suggested_and_a_far_one_is_not() {
        let items = known(&[("prisma-schema", "prisma-schema"), ("deps", "workspace-dependencies")]);
        assert_eq!(suggest("prisma-shema", &items).as_deref(), Some("did you mean `prisma-schema`?"));
        assert_eq!(suggest("dep", &items).as_deref(), Some("did you mean `deps`?"));
        assert_eq!(suggest("no-such-projection", &items), None);
    }
}
