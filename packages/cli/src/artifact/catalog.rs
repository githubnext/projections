//! A definition's catalogs (decision 0115): one language's words for a projection, in
//! `messages/<locale>.json` beside its `projection.json`, keyed by a JSON Pointer to the definition's own text (its
//! title, description, nouns and field phrases) or by a message ID of the kit or a renderer that it rewords for its own
//! projection. The CLI checks them against the definition and records them with its extractions
//! (`provenance.definitionCatalogs`), outside the definition digest: words never change a comparison.
//!
//! The bounds are the schemas' (`packages/schemas/src/constants.ts`), which `definition-catalog/v0.json` holds and a
//! test below compares with these.

use anyhow::{Result, anyhow, ensure};
use serde_json::{Map, Value};

use super::{FieldError, values::pointer_token};

/// The most catalog files (languages) one definition has (`maxDefinitionCatalogs`).
pub const MAX_CATALOGS: usize = 64;
/// The most bytes one catalog file holds: room for a definition's own words and many reworded messages, while
/// [`MAX_CATALOGS`] of them (8 MiB) stay well within the room a saved extraction keeps for its provenance
/// ([`super::MAX_ARTIFACT_BYTES`]).
pub const MAX_CATALOG_BYTES: usize = 128 * 1024;
/// The most entries one catalog holds (`maxCatalogEntries`).
const MAX_ENTRIES: usize = 1024;
/// The longest key, in characters (`maxCatalogKeyLength`).
const MAX_KEY_CHARS: usize = 512;
/// The longest text an entry words, in characters (`maxCatalogTextLength`).
const MAX_TEXT_CHARS: usize = 2000;
/// The longest form of a noun, in characters (`maxCatalogNounWordLength`).
const MAX_NOUN_WORD_CHARS: usize = 64;
/// The longest name of a noun's case, variant, gender or trait, in characters (`maxGrammarNameLength`).
const MAX_GRAMMAR_NAME_CHARS: usize = 32;
/// The most cases, variants or traits one noun has (`maxGrammarNames`).
const MAX_GRAMMAR_NAMES: usize = 16;

/// A noun's plural categories, CLDR's; `other` is required.
const PLURAL_CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// What a catalog words under a JSON Pointer into its definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wording {
    /// Text, worded as non-blank text: the title, the description or a field's phrase.
    Text,
    /// A noun, worded with its forms: the projection's noun or a kind's.
    Noun,
}

/// Whether `tag` is a BCP 47 locale tag a catalog may be named by: a language of two or three letters, then optionally
/// a four-letter script, a region (two letters or three digits) and variants (`en`, `pt-BR`, `zh-Hant-TW`,
/// `de-DE-1996`), as the definition catalog schema's `$defs/locale` says.
pub fn is_locale(tag: &str) -> bool {
    let letters = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphabetic());
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let alphanumeric = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let mut parts = tag.split('-').peekable();
    if !parts
        .next()
        .is_some_and(|language| (2..=3).contains(&language.len()) && letters(language))
    {
        return false;
    }
    parts.next_if(|script| script.len() == 4 && letters(script));
    parts.next_if(|region| (region.len() == 2 && letters(region)) || (region.len() == 3 && digits(region)));
    // A variant said twice (`en-1996-1996`), in any case, isn't a tag `Intl.Locale` takes.
    let mut variants = std::collections::HashSet::new();
    parts.all(|variant| {
        let first_digit = variant.bytes().next().is_some_and(|byte| byte.is_ascii_digit());
        alphanumeric(variant)
            && ((5..=8).contains(&variant.len()) || (variant.len() == 4 && first_digit))
            && variants.insert(variant.to_ascii_lowercase())
    })
}

/// A validation error at `pointer` in the catalog.
fn at(pointer: &str, message: String) -> anyhow::Error {
    FieldError {
        pointer: pointer.to_owned(),
        message,
    }
    .into()
}

/// The tokens of `pointer`, a JSON Pointer (RFC 6901) that starts with `/`, unescaped: `~1` is `/` and `~0` is `~`.
fn tokens(pointer: &str) -> Option<Vec<String>> {
    pointer
        .strip_prefix('/')?
        .split('/')
        .map(|token| {
            let escapes_valid = token.split('~').skip(1).all(|after| after.starts_with(['0', '1']));
            escapes_valid.then(|| token.replace("~1", "/").replace("~0", "~"))
        })
        .collect()
}

/// What the definition text `pointer` names is worded as, or `None` when it names no text the (recorded) definition has.
fn wording(definition: &Value, pointer: &[String]) -> Option<Wording> {
    let tokens: Vec<&str> = pointer.iter().map(String::as_str).collect();
    let presentation = &definition["presentation"];
    let (found, wording) = match tokens.as_slice() {
        ["title"] => (definition.get("title"), Wording::Text),
        ["description"] => (definition.get("description"), Wording::Text),
        ["presentation", "noun"] => (presentation.get("noun"), Wording::Noun),
        ["presentation", "kinds", kind, "noun"] => (presentation["kinds"].get(*kind).and_then(|kind| kind.get("noun")), Wording::Noun),
        ["presentation", "kinds", kind, "fields", field, "phrase"] => (
            presentation["kinds"]
                .get(*kind)
                .and_then(|kind| kind["fields"].get(*field))
                .and_then(|field| field.get("phrase")),
            Wording::Text,
        ),
        _ => (None, Wording::Text),
    };
    found.map(|_| wording)
}

/// `value` as text of at most `maximum` characters, which isn't blank unless `blank` allows it.
fn words<'a>(value: &'a Value, maximum: usize, blank: bool, pointer: &str, what: &str) -> Result<&'a str> {
    let text = match value.as_str() {
        Some(text) if blank && !text.contains('\0') => text,
        Some(_) => super::text(value, what).map_err(|error| at(pointer, format!("{error:#}")))?,
        None => return Err(at(pointer, format!("{what} must be text"))),
    };
    if text.chars().count() > maximum {
        return Err(at(pointer, format!("{what} is at most {maximum} characters")));
    }
    Ok(text)
}

/// `value`'s object, with only `allowed` keys.
fn closed<'a>(value: &'a Value, allowed: &[&str], pointer: &str, what: &str) -> Result<&'a Map<String, Value>> {
    let object = value.as_object().ok_or_else(|| at(pointer, format!("{what} must be an object")))?;
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(at(
            &format!("{pointer}/{}", pointer_token(key)),
            format!("{what} has unknown field {key}: it may have {}", allowed.join(", ")),
        ));
    }
    Ok(object)
}

/// A noun's forms by plural category, `other` required.
fn forms(value: &Value, pointer: &str, what: &str) -> Result<()> {
    let forms = closed(value, &PLURAL_CATEGORIES, pointer, what)?;
    if !forms.contains_key("other") {
        return Err(at(
            pointer,
            format!("{what} has no other: every noun has its form for any count, as `\"other\": \"…\"`"),
        ));
    }
    for (category, form) in forms {
        let pointer = format!("{pointer}/{category}");
        words(form, MAX_NOUN_WORD_CHARS, false, &pointer, &format!("{what}.{category}"))?;
    }
    Ok(())
}

/// A map by grammar name (a noun's `cases`, `variants` or `traits`), each entry checked by `check`.
fn named(value: &Value, pointer: &str, what: &str, check: impl Fn(&Value, &str, &str) -> Result<()>) -> Result<()> {
    let names = value.as_object().ok_or_else(|| at(pointer, format!("{what} must be an object")))?;
    if names.len() > MAX_GRAMMAR_NAMES {
        return Err(at(pointer, format!("{what} has at most {MAX_GRAMMAR_NAMES} names")));
    }
    for (name, entry) in names {
        let pointer = format!("{pointer}/{}", pointer_token(name));
        if name.is_empty() || name.chars().count() > MAX_GRAMMAR_NAME_CHARS {
            return Err(at(
                &pointer,
                format!("{what} names each entry with 1 to {MAX_GRAMMAR_NAME_CHARS} characters"),
            ));
        }
        check(entry, &pointer, &format!("{what}.{name}"))?;
    }
    Ok(())
}

/// A grammar name as a value: a noun's `gender`, or one of its `traits`.
fn grammar_name(value: &Value, pointer: &str, what: &str) -> Result<()> {
    if words(value, MAX_GRAMMAR_NAME_CHARS, true, pointer, what)?.is_empty() {
        return Err(at(pointer, format!("{what} must not be empty")));
    }
    Ok(())
}

/// One set of a noun's forms: `forms`, and its `cases`.
fn variant(value: &Value, pointer: &str, what: &str) -> Result<()> {
    let variant = closed(value, &["forms", "cases"], pointer, what)?;
    noun_forms(variant, pointer, what)
}

/// A noun's or variant's `forms` (required) and `cases`.
fn noun_forms(noun: &Map<String, Value>, pointer: &str, what: &str) -> Result<()> {
    let Some(value) = noun.get("forms") else {
        return Err(at(
            pointer,
            format!("{what} has no forms: a noun is worded as {{\"forms\": {{\"one\": …, \"other\": …}}}}"),
        ));
    };
    forms(value, &format!("{pointer}/forms"), &format!("{what}.forms"))?;
    if let Some(cases) = noun.get("cases") {
        named(cases, &format!("{pointer}/cases"), &format!("{what}.cases"), forms)?;
    }
    Ok(())
}

/// A catalog's noun: its forms and cases, and optionally its gender, variants and traits.
fn noun(value: &Value, pointer: &str, what: &str) -> Result<()> {
    let noun = closed(value, &["forms", "cases", "gender", "variants", "traits"], pointer, what)?;
    noun_forms(noun, pointer, what)?;
    if let Some(gender) = noun.get("gender") {
        grammar_name(gender, &format!("{pointer}/gender"), &format!("{what}.gender"))?;
    }
    if let Some(variants) = noun.get("variants") {
        named(variants, &format!("{pointer}/variants"), &format!("{what}.variants"), variant)?;
    }
    if let Some(traits) = noun.get("traits") {
        named(traits, &format!("{pointer}/traits"), &format!("{what}.traits"), grammar_name)?;
    }
    Ok(())
}

/// One entry of a catalog, under `key`, checked against `definition`.
fn entry(definition: &Value, key: &str, value: &Value) -> Result<()> {
    let pointer = format!("/{}", pointer_token(key));
    if key.is_empty() || key.chars().count() > MAX_KEY_CHARS {
        return Err(at(&pointer, format!("A catalog's keys are 1 to {MAX_KEY_CHARS} characters")));
    }
    if !key.starts_with('/') {
        // A message ID the definition rewords: text, blank included (its owner decides what a blank message does), or
        // a noun.
        if value.is_object() {
            return noun(value, &pointer, key);
        }
        words(value, MAX_TEXT_CHARS, true, &pointer, key)?;
        return Ok(());
    }
    let Some(tokens) = tokens(key) else {
        return Err(at(
            &pointer,
            format!("{key} is not a JSON Pointer: inside a name, write `/` as ~1 and `~` as ~0"),
        ));
    };
    match wording(definition, &tokens) {
        Some(Wording::Noun) if value.is_object() => noun(value, &pointer, key),
        Some(Wording::Noun) => Err(at(
            &pointer,
            format!("{key} is a noun: word it with its forms, as {{\"forms\": {{\"one\": …, \"other\": …}}}}"),
        )),
        Some(Wording::Text) => words(value, MAX_TEXT_CHARS, false, &pointer, key).map(|_| ()),
        None => Err(at(
            &pointer,
            format!(
                "{key} names no text the definition has: a key that starts with / is a JSON Pointer to its /title, /description, /presentation/noun, a kind's /presentation/kinds/<kind>/noun or a field's /presentation/kinds/<kind>/fields/<field>/phrase, each only where the definition has it"
            ),
        )),
    }
}

/// A catalog, checked against `definition` (as recorded, with its built-in extractor's default noun and phrases): its
/// pointers name text the definition has, worded as text or, for a noun, as a noun with `forms.other`; its message IDs
/// are text or nouns; and it keeps within the schema's bounds. Errors carry the offending entry's pointer in the file.
pub fn validate_catalog(value: &Value, definition: &Value) -> Result<Value> {
    let entries = value
        .as_object()
        .ok_or_else(|| anyhow!("A catalog must be an object of words by JSON Pointer or message ID"))?;
    ensure!(entries.len() <= MAX_ENTRIES, "A catalog holds at most {MAX_ENTRIES} entries");
    for (key, value) in entries {
        entry(definition, key, value)?;
    }
    Ok(value.clone())
}

/// A saved extraction's `provenance.definitionCatalogs`: at most [`MAX_CATALOGS`] catalogs by locale, each checked
/// against `definition` (as recorded) by [`validate_catalog`].
pub fn validate_catalogs(value: &Value, definition: &Value) -> Result<Value> {
    let catalogs = value
        .as_object()
        .ok_or_else(|| anyhow!("provenance.definitionCatalogs must be an object of catalogs by locale"))?;
    ensure!(
        catalogs.len() <= MAX_CATALOGS,
        "provenance.definitionCatalogs holds at most {MAX_CATALOGS} catalogs"
    );
    let mut checked = Map::new();
    for (locale, catalog) in catalogs {
        ensure!(
            is_locale(locale),
            "provenance.definitionCatalogs has {locale:?}, which isn't a BCP 47 locale tag"
        );
        ensure!(
            !checked.keys().any(|known| known.eq_ignore_ascii_case(locale)),
            "provenance.definitionCatalogs has two catalogs of the locale {locale:?}: keep one"
        );
        let catalog = validate_catalog(catalog, definition)
            .map_err(|error| anyhow!("provenance.definitionCatalogs.{locale}{}: {error:#}", error_at(&error)))?;
        checked.insert(locale.clone(), catalog);
    }
    Ok(Value::Object(checked))
}

/// The pointer a catalog's error has, for a message about a catalog inside a document.
fn error_at(error: &anyhow::Error) -> String {
    error
        .downcast_ref::<FieldError>()
        .map(|field| field.pointer.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
