//! How much of a definition's own text each of its catalogs words: the texts a catalog may word
//! ([`definition_texts`]), and, for each locale, those its catalog leaves to the definition's English
//! ([`catalog_coverage`]). A text left out isn't an error: a view says it in English, message by message.

use serde_json::{Map, Value, json};

/// A JSON Pointer token, escaped (RFC 6901): `~` is `~0` and `/` is `~1`.
fn token(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// Every text of `definition` a catalog may word, by JSON Pointer, in the order a reader meets them: its title and
/// description, its noun, then each kind's noun and its fields' phrases.
pub fn definition_texts(definition: &Value) -> Vec<String> {
    let mut texts: Vec<String> = ["title", "description"]
        .into_iter()
        .filter(|field| definition.get(*field).is_some())
        .map(|field| format!("/{field}"))
        .collect();
    let presentation = &definition["presentation"];
    if presentation.get("noun").is_some() {
        texts.push("/presentation/noun".to_owned());
    }
    for (kind, value) in presentation["kinds"].as_object().into_iter().flatten() {
        let kind_pointer = format!("/presentation/kinds/{}", token(kind));
        if value.get("noun").is_some() {
            texts.push(format!("{kind_pointer}/noun"));
        }
        for (field, value) in value["fields"].as_object().into_iter().flatten() {
            if value.get("phrase").is_some() {
                texts.push(format!("{kind_pointer}/fields/{}/phrase", token(field)));
            }
        }
    }
    texts
}

/// A locale tag's subtags up to its first singleton (an extension or private use), lowercase: what its chain is made of.
fn base_subtags(tag: &str) -> Vec<String> {
    tag.split('-')
        .take_while(|subtag| subtag.len() != 1)
        .map(str::to_ascii_lowercase)
        .collect()
}

/// The catalogs a view in `locale` reads before English, as its chain walks them: `locale`'s own, then each of
/// `catalogs` whose tag is a shorter form of it (`fr` for `fr-CA`).
fn chain<'a>(locale: &str, catalogs: &'a Map<String, Value>) -> Vec<&'a Value> {
    let subtags = base_subtags(locale);
    let mut found: Vec<(usize, &Value)> = catalogs
        .iter()
        .filter_map(|(tag, catalog)| {
            let other = base_subtags(tag);
            subtags.starts_with(&other).then_some((other.len(), catalog))
        })
        .collect();
    found.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
    found.into_iter().map(|(_, catalog)| catalog).collect()
}

/// For each of `catalogs` (by locale, as `provenance.definitionCatalogs` records them), how many of `definition`'s
/// texts a view in that locale words (from its catalog or a shorter locale's, `fr` under `fr-CA`) and which it leaves to
/// English (`untranslated`), by locale in order. Another owner's IDs a catalog rewords aren't the definition's text, so
/// they don't count.
pub fn catalog_coverage(definition: &Value, catalogs: &Map<String, Value>) -> Vec<Value> {
    let texts = definition_texts(definition);
    let mut locales: Vec<&String> = catalogs.keys().collect();
    locales.sort();
    locales
        .into_iter()
        .map(|locale| {
            let read = chain(locale, catalogs);
            let untranslated: Vec<&String> = texts
                .iter()
                .filter(|pointer| !read.iter().any(|catalog| catalog.get(pointer.as_str()).is_some()))
                .collect();
            json!({"locale": locale, "translated": texts.len() - untranslated.len(), "total": texts.len(), "untranslated": untranslated})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_locale_says_which_of_the_definition_s_texts_fall_back_to_english() {
        let definition = json!({"id": "flows", "title": "Flows", "presentation": {"noun": {"singular": "flow", "plural": "flows"},
            "kinds": {"job/step": {"noun": {"singular": "step", "plural": "steps"}, "fields": {"runs-on": {"phrase": "runs on"}}}}}});
        assert_eq!(
            definition_texts(&definition),
            [
                "/title",
                "/presentation/noun",
                "/presentation/kinds/job~1step/noun",
                "/presentation/kinds/job~1step/fields/runs-on/phrase"
            ]
        );
        let catalogs = json!({
            "fr": {"/title": "Flux", "/presentation/noun": {"forms": {"one": "flux", "other": "flux"}}},
            "de": {"/title": "Abläufe", "/presentation/noun": {"forms": {"one": "Ablauf", "other": "Abläufe"}},
                "/presentation/kinds/job~1step/noun": {"forms": {"one": "Schritt", "other": "Schritte"}},
                "/presentation/kinds/job~1step/fields/runs-on/phrase": "läuft auf", "status.added": "Neu"},
        });
        let coverage = catalog_coverage(&definition, catalogs.as_object().unwrap());
        // By locale; a reworded ID of another owner's isn't the definition's text.
        assert_eq!(
            coverage[0],
            json!({"locale": "de", "translated": 4, "total": 4, "untranslated": []})
        );
        assert_eq!(
            coverage[1],
            json!({"locale": "fr", "translated": 2, "total": 4,
                "untranslated": ["/presentation/kinds/job~1step/noun", "/presentation/kinds/job~1step/fields/runs-on/phrase"]})
        );
        // A regional catalog's gaps that its language's catalog words aren't English: `fr` words `fr-CA`'s title.
        let regional = json!({"fr": {"/title": "Flux"}, "fr-CA": {"/presentation/noun": {"forms": {"one": "flux", "other": "flux"}}}});
        let coverage = catalog_coverage(&definition, regional.as_object().unwrap());
        assert_eq!(
            (coverage[1]["locale"].as_str(), coverage[1]["translated"].as_u64()),
            (Some("fr-CA"), Some(2)),
            "{coverage:?}"
        );
    }
}
