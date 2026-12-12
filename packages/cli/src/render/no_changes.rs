//! What a comparison without changes says: scoped to what its projection tracks, so it never reads as the change
//! changing nothing. The renderer SDK's `noChangesWords` words the kit's NoChanges pane and the host's summary alike;
//! `packages/schemas/fixtures/no-changes-wording.json` holds both to it.

use serde_json::Value;

/// The words for a comparison without changes ([`no_changes_words`]).
#[derive(Debug, PartialEq, Eq)]
pub struct NoChangesWords {
    /// `No workflow changes`, or without a noun `No changes tracked by “CI”`.
    pub heading: String,
    /// `Both revisions present the same items.`, whatever the projection tracks: it may track one or many.
    pub detail: String,
    /// The heading and the detail as one line: `No workflow changes. Both revisions present the same items.`
    pub sentence: String,
}

/// What a comparison without changes says, from the definition's `title` and its declared `noun`
/// (`presentation.noun`, `{singular, plural}`), each as written: "No request flow changes" with a noun, else "No
/// changes tracked by “Go request flows”". A noun without both words counts as none.
pub fn no_changes_words(title: &str, noun: &Value) -> NoChangesWords {
    let singular = noun["singular"].as_str().filter(|_| noun["plural"].is_string());
    let heading = match singular {
        Some(singular) => format!("No {singular} changes"),
        None => format!("No changes tracked by “{title}”"),
    };
    let detail = "Both revisions present the same items.".to_owned();
    let sentence = format!("{heading}. {detail}");
    NoChangesWords { heading, detail, sentence }
}

/// [`no_changes_words`] for a comparison document: the after revision's title and the noun of the definition it was
/// extracted with, as the viewer shows the current definition's.
pub fn document_no_changes(document: &Value) -> NoChangesWords {
    let after = &document["after"];
    no_changes_words(
        after["projection"]["title"].as_str().unwrap_or_default(),
        &after["provenance"]["definition"]["presentation"]["noun"],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn words_every_shared_case_as_the_renderer_sdk_does() {
        let fixture: Value = serde_json::from_str(include_str!("../../../schemas/fixtures/no-changes-wording.json")).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let projection = &case["projection"];
            let words = no_changes_words(projection["title"].as_str().unwrap(), &projection["noun"]);
            let id = &case["id"];
            assert_eq!(words.heading, case["heading"].as_str().unwrap(), "{id}");
            assert_eq!(words.detail, case["detail"].as_str().unwrap(), "{id}");
            assert_eq!(words.sentence, case["sentence"].as_str().unwrap(), "{id}");
        }
    }

    #[test]
    fn a_document_reads_the_after_definitions_noun_else_its_title() {
        let side =
            |noun: Value| json!({"projection": {"title": "CI jobs"}, "provenance": {"definition": {"presentation": {"noun": noun}}}});
        let declared = json!({"after": side(json!({"singular": "workflow", "plural": "workflows"}))});
        assert_eq!(document_no_changes(&declared).heading, "No workflow changes");
        let undeclared = json!({"after": {"projection": {"title": "CI jobs"}, "provenance": {"definition": {}}}});
        assert_eq!(document_no_changes(&undeclared).heading, "No changes tracked by “CI jobs”");
    }
}
