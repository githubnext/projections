//! The locale a page is written in (`--locale`): its language, and the definition catalogs it carries.

use std::borrow::Cow;

use serde_json::{Value, json};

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

/// The document a page written in `locale` carries: with only the catalogs its view may read ([`catalogs_read_in`]);
/// as it is for a page written without one.
pub(super) fn carried<'a>(document: Cow<'a, Value>, locale: Option<&str>) -> Cow<'a, Value> {
    match locale {
        Some(locale) => Cow::Owned(catalogs_read_in(document.into_owned(), locale)),
        None => document,
    }
}

/// Records in a page's `data` the locale it is written in, so its view words in it for every reader.
pub(super) fn record(data: &mut Value, locale: Option<&str>) {
    if let Some(locale) = locale {
        data["locale"] = json!(locale);
    }
}

/// Two-letter codes `Intl.Locale` (and so the renderer SDK, which keys catalogs by `Intl.Locale(tag).baseName`) reads as
/// another language, beyond the deprecated codes a catalog may not be named by (`artifact::preferred_locale`): `sh` is
/// `sr-Latn`, `tl` is `fil`. Listed by canonicalizing every two-letter code with `Intl.Locale`. Norwegian's three count
/// as one, since `no-bokmal` is `nb` and `no-nynorsk` `nn`.
const LANGUAGE_ALIASES: &[(&str, &str)] = &[("bh", "bho"), ("sh", "sr"), ("tl", "fil"), ("tw", "ak"), ("nb", "no"), ("nn", "no")];

/// `document` (an extraction or a comparison's two) with only the definition catalogs a view in `locale` may read: those
/// of its language and English's, as the renderer SDK's chain (`localeChain`) reaches no further. A language the CLI
/// can't tell for certain, which `Intl` may read as another (any but a two-letter code), keeps its catalogs, and a
/// `locale` of such a language keeps every catalog.
fn catalogs_read_in(mut document: Value, locale: &str) -> Value {
    let Some(language) = two_letter_language(locale) else {
        return document;
    };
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
            catalogs.retain(|key, _| two_letter_language(key).is_none_or(|of| of == language || of == ENGLISH));
        }
    }
    document
}

/// A locale tag's language as the renderer SDK reads it, lowercase, when it is a two-letter code (a deprecated or
/// aliased one as the language replacing it); `None` for any other, which `Intl` may read as another language.
fn two_letter_language(tag: &str) -> Option<String> {
    let current = crate::artifact::preferred_locale(tag).unwrap_or_else(|| tag.to_owned());
    let language = current.split('-').next()?.to_ascii_lowercase();
    let language = LANGUAGE_ALIASES
        .iter()
        .find_map(|(alias, replacing)| (*alias == language).then(|| (*replacing).to_owned()))
        .unwrap_or(language);
    (language.len() == 2 || LANGUAGE_ALIASES.iter().any(|(_, replacing)| *replacing == language)).then_some(language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_page_in_a_locale_keeps_the_catalogs_of_its_language_and_english() {
        let catalogs = json!({"de": {}, "de-CH": {}, "de-AT": {}, "fr": {}, "en": {}, "en-u-nu-latn": {}, "gsw": {}});
        let side = json!({"provenance": {"definitionCatalogs": catalogs}});
        let comparison = json!({"format": "projections.comparison", "before": side, "after": side});
        let kept = catalogs_read_in(comparison, "de-ch");
        for side in ["before", "after"] {
            let locales: Vec<&String> = kept[side]["provenance"]["definitionCatalogs"].as_object().unwrap().keys().collect();
            // `gsw` isn't a two-letter code: `Intl` could read it as another language, so it stays.
            assert_eq!(locales, ["de", "de-AT", "de-CH", "en", "en-u-nu-latn", "gsw"], "{side}");
        }
        let extraction = |catalogs: Value| json!({"format": "projections.extraction", "provenance": {"definitionCatalogs": catalogs}});
        let kept =
            |catalogs: Value, locale: &str| catalogs_read_in(extraction(catalogs), locale)["provenance"]["definitionCatalogs"].clone();
        // A deprecated or aliased code is read as the language replacing it, either way round.
        assert_eq!(kept(json!({"iw": {}, "he": {}, "de": {}}), "he-IL"), json!({"iw": {}, "he": {}}));
        assert_eq!(
            kept(json!({"sr-Latn": {}, "sr": {}, "hr": {}}), "sh"),
            json!({"sr-Latn": {}, "sr": {}})
        );
        assert_eq!(kept(json!({"tl": {}, "fil": {}, "es": {}}), "fil"), json!({"tl": {}, "fil": {}}));
        assert_eq!(kept(json!({"id": {}, "in": {}, "ms": {}}), "in"), json!({"id": {}, "in": {}}));
        let norwegian = json!({"nb": {}, "nn": {}, "no": {}, "no-bokmal": {}, "da": {}});
        for locale in ["no-bokmal", "nb", "nn-NO"] {
            assert_eq!(
                kept(norwegian.clone(), locale),
                json!({"nb": {}, "nn": {}, "no": {}, "no-bokmal": {}}),
                "{locale}"
            );
        }
        // A locale whose language isn't a two-letter code (`ind` is `id`) keeps every catalog.
        assert_eq!(kept(json!({"id": {}, "ms": {}}), "ind"), json!({"id": {}, "ms": {}}));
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
