//! The locale a page is written in (`--locale`): its language, and the definition catalogs it carries.

use serde_json::Value;

/// A page's language unless it is written in another (`--locale`).
pub(super) const ENGLISH: &str = "en";

/// ` lang="en"` for what a page in `lang` says in English before its view runs, unless the page is in English.
pub(super) fn english_within(lang: &str) -> &'static str {
    if lang
        .split('-')
        .next()
        .is_some_and(|language| language.eq_ignore_ascii_case(ENGLISH))
    {
        ""
    } else {
        r#" lang="en""#
    }
}

/// `document` (an extraction or a comparison's two) with only the definition catalogs a view in `locale` reads: those
/// of its fallback chain, as the renderer SDK walks it (`localeChain`): the tag, then each shorter one, then English.
pub(super) fn catalogs_read_in(mut document: Value, locale: &str) -> Value {
    let chain = locale_chain(locale);
    let sides: &[&str] = if document["format"] == "projections.comparison" {
        &["before", "after"]
    } else {
        &[""]
    };
    for side in sides {
        let provenance = if side.is_empty() {
            &mut document["provenance"]
        } else {
            &mut document[*side]["provenance"]
        };
        if let Some(catalogs) = provenance.get_mut("definitionCatalogs").and_then(Value::as_object_mut) {
            catalogs.retain(|key, _| chain.contains(&base_locale(key)));
        }
    }
    document
}

/// The locales a view in `locale` reads catalogs of, lowercase: its base tag, each shorter one, then English.
fn locale_chain(locale: &str) -> Vec<String> {
    let base = base_locale(locale);
    let subtags: Vec<&str> = base.split('-').collect();
    let mut chain: Vec<String> = (1..=subtags.len()).rev().map(|count| subtags[..count].join("-")).collect();
    if !chain.iter().any(|tag| tag == ENGLISH) {
        chain.push(ENGLISH.to_owned());
    }
    chain
}

/// A locale tag's base, as a catalog is matched by: without its extensions and private use (from its first singleton),
/// a deprecated code as the one replacing it, lowercase.
fn base_locale(tag: &str) -> String {
    let current = crate::artifact::preferred_locale(tag).unwrap_or_else(|| tag.to_owned());
    let base: Vec<&str> = current.split('-').take_while(|subtag| subtag.len() != 1).collect();
    base.join("-").to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_page_in_a_locale_keeps_only_the_catalogs_its_view_reads() {
        assert_eq!(locale_chain("de-CH"), ["de-ch", "de", "en"]);
        assert_eq!(locale_chain("zh-Hant-TW-u-nu-hanidec"), ["zh-hant-tw", "zh-hant", "zh", "en"]);
        assert_eq!(locale_chain("en-GB"), ["en-gb", "en"]);
        let catalogs = json!({"de": {}, "de-CH": {}, "de-AT": {}, "fr": {}, "en": {}, "en-u-nu-latn": {}});
        let side = json!({"provenance": {"definitionCatalogs": catalogs}});
        let comparison = json!({"format": "projections.comparison", "before": side, "after": side});
        let kept = catalogs_read_in(comparison, "de-ch");
        for side in ["before", "after"] {
            let locales: Vec<&String> = kept[side]["provenance"]["definitionCatalogs"].as_object().unwrap().keys().collect();
            assert_eq!(locales, ["de", "de-CH", "en", "en-u-nu-latn"], "{side}");
        }
        // A deprecated code is read as the one replacing it.
        let extraction = json!({"format": "projections.extraction", "provenance": {"definitionCatalogs": {"iw": {}, "he": {}, "de": {}}}});
        let kept = catalogs_read_in(extraction, "he-IL");
        assert_eq!(kept["provenance"]["definitionCatalogs"], json!({"iw": {}, "he": {}}));
    }

    #[test]
    fn a_page_in_a_locale_says_so_and_marks_what_it_says_in_english() {
        let document = json!({"format": "projections.extraction", "projection": {"id": "deps", "title": "Dependencies"}});
        assert!(super::super::file_html(&document, "{}", "", "", "", "en").contains(r#"<html lang="en">"#));
        assert!(super::super::file_html(&document, "{}", "", "", "", "pt-BR").contains(r#"<html lang="pt-BR">"#));
    }

    #[test]
    fn what_a_page_says_in_english_is_marked_so_unless_the_page_is_english() {
        assert_eq!(english_within("en-GB"), "");
        assert_eq!(english_within("de"), r#" lang="en""#);
    }
}
