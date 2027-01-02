//! The languages step of `projections check`: how much of the definition's own text each of its catalogs words.
//! A text a catalog leaves out is said in English, so the step reports it and never fails for it; a catalog with
//! errors makes the definition invalid, which the check reports before it gets here.

use super::{constants::MAX_NAMED_LOCALES, step};
use crate::runtime::Runner;
use serde_json::{Value, json};

/// The languages step for `definition`, with each locale's coverage (`languages`), or `None` when it has no catalogs.
pub(super) fn languages_step(runner: &Runner, definition: &Value) -> Option<Value> {
    let catalogs = match runner.catalogs_at("working-tree", definition) {
        Ok(Some(catalogs)) => catalogs,
        Ok(None) => return None,
        Err(error) => return Some(step("languages", "Languages", "fail", format!("{error:#}"))),
    };
    // As the catalogs are checked and viewers word them: against the definition as recorded, with its built-in
    // extractor's default nouns and phrases.
    let recorded = crate::artifact::recorded_definition(definition);
    let coverage = crate::artifact::catalog_coverage(&recorded, catalogs.as_object()?);
    let mut languages = step("languages", "Languages", "pass", summary(&coverage));
    languages["languages"] = json!(coverage);
    Some(languages)
}

/// The step's line: each locale and how much it words, `de all 4 texts, fr 2 of 4`, naming at most
/// [`MAX_NAMED_LOCALES`].
fn summary(coverage: &[Value]) -> String {
    let mut named: Vec<String> = coverage.iter().take(MAX_NAMED_LOCALES).map(locale_words).collect();
    if coverage.len() > MAX_NAMED_LOCALES {
        named.push(format!("{} more", coverage.len() - MAX_NAMED_LOCALES));
    }
    let complete = coverage.iter().all(|locale| locale["translated"] == locale["total"]);
    if complete {
        named.join(", ")
    } else {
        format!("{}; the rest is said in English", named.join(", "))
    }
}

/// One locale's coverage in the step's line.
fn locale_words(coverage: &Value) -> String {
    let locale = coverage["locale"].as_str().unwrap_or_default();
    let (translated, total) = (
        coverage["translated"].as_u64().unwrap_or(0),
        coverage["total"].as_u64().unwrap_or(0),
    );
    if translated == total {
        format!("{locale} all {total}")
    } else {
        format!("{locale} {translated} of {total}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_built_in_extractor_s_default_noun_is_the_definition_s_text_too() {
        // Catalogs are checked, and viewers word them, against the recorded definition, with its built-in defaults.
        let definition = json!({"id": "flows", "title": "Flows", "extractor": "go-request-flows", "renderer": "graph"});
        let recorded = crate::artifact::recorded_definition(&definition);
        let texts = crate::artifact::catalog_coverage(&recorded, json!({"fr": {"/title": "Flux"}}).as_object().unwrap());
        assert!(texts[0]["total"].as_u64().unwrap() > 1, "{texts:?}");
        assert!(
            texts[0]["untranslated"]
                .as_array()
                .unwrap()
                .iter()
                .any(|pointer| pointer == "/presentation/noun"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_line_names_each_locale_s_share_up_to_a_few() {
        let locale = |locale: &str, translated: u64| json!({"locale": locale, "translated": translated, "total": 4});
        assert_eq!(
            summary(&[locale("de", 4), locale("fr", 2)]),
            "de all 4, fr 2 of 4; the rest is said in English"
        );
        assert_eq!(summary(&[locale("de", 4)]), "de all 4");
        let many: Vec<Value> = ["a1", "b1", "c1", "d1", "e1", "f1"].iter().map(|tag| locale(tag, 1)).collect();
        assert!(
            summary(&many).starts_with("a1 1 of 4, b1 1 of 4, c1 1 of 4, d1 1 of 4, 2 more;"),
            "{}",
            summary(&many)
        );
    }
}
