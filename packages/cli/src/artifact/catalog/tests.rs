use serde_json::json;

use super::*;

fn definition() -> Value {
    json!({"id": "deps", "title": "Dependencies", "extractor": "repository-map", "renderer": "graph",
        "presentation": {"noun": {"singular": "package", "plural": "packages"},
            "kinds": {"a/b": {"noun": {"singular": "crate", "plural": "crates"},
                "fields": {"version": {"phrase": "requires"}}}}}})
}

fn noun() -> Value {
    json!({"forms": {"one": "paquete", "other": "paquetes"}, "gender": "masculine"})
}

/// The pointer and message of the error `catalog` fails with.
fn failure(catalog: Value) -> (String, String) {
    let error = validate_catalog(&catalog, &definition()).expect_err("an invalid catalog");
    let pointer = error
        .downcast_ref::<FieldError>()
        .map(|field| field.pointer.clone())
        .unwrap_or_default();
    (pointer, format!("{error:#}"))
}

#[test]
fn a_catalog_words_the_text_and_nouns_its_definition_has_and_rewords_message_ids() {
    let catalog = json!({
        "/title": "Dependencias",
        "/presentation/noun": noun(),
        "/presentation/kinds/a~1b/noun": {"forms": {"other": "crates"},
            "cases": {"accusative": {"other": "crates"}}, "variants": {"definite": {"forms": {"other": "los crates"}}},
            "traits": {"animacy": "inanimate"}},
        "/presentation/kinds/a~1b/fields/version/phrase": "requiere",
        "legend.entity-kinds": "",
        "kit.summary.nothing": "Nada"
    });
    assert_eq!(validate_catalog(&catalog, &definition()).unwrap(), catalog);
}

#[test]
fn a_pointer_to_text_the_definition_lacks_is_reported_at_its_key() {
    for key in [
        "/description",
        "/presentation/kinds/c/noun",
        "/presentation/kinds/a~1b/fields/name/phrase",
        "/id",
        "/a~2b",
    ] {
        let (pointer, message) = failure(json!({key: "x"}));
        assert_eq!(pointer, format!("/{}", key.replace('~', "~0").replace('/', "~1")), "{message}");
    }
    assert!(failure(json!({"/renderer": "x"})).1.contains("names no text the definition has"));
}

#[test]
fn a_noun_needs_its_form_for_any_count() {
    let (pointer, message) = failure(json!({"/presentation/noun": {"forms": {"one": "paquete"}}}));
    assert_eq!(pointer, "/~1presentation~1noun/forms");
    assert!(message.contains("has no other"), "{message}");
    // A noun is worded as a noun, and text as text.
    assert!(failure(json!({"/presentation/noun": "paquetes"})).1.contains("is a noun"));
    assert!(failure(json!({"/title": noun()})).1.contains("must be text"));
    assert!(failure(json!({"/title": "  "})).1.contains("nonempty"));
    let (pointer, _) = failure(json!({"/presentation/noun": {"forms": {"other": "paquetes"}, "article": "el"}}));
    assert_eq!(pointer, "/~1presentation~1noun/article");
}

#[test]
fn a_catalog_keeps_within_the_schema_s_bounds() {
    assert!(failure(json!({"/title": "x".repeat(MAX_TEXT_CHARS + 1)})).1.contains("at most"));
    assert!(failure(json!({"x".repeat(MAX_KEY_CHARS + 1): "x"})).1.contains("characters"));
    let forms = json!({"other": "x".repeat(MAX_NOUN_WORD_CHARS + 1)});
    assert!(failure(json!({"/presentation/noun": {"forms": forms}})).1.contains("at most"));
    let cases: Map<String, Value> = (0..=MAX_GRAMMAR_NAMES)
        .map(|index| (format!("c{index}"), json!({"other": "x"})))
        .collect();
    assert!(
        failure(json!({"/presentation/noun": {"forms": {"other": "x"}, "cases": cases}}))
            .1
            .contains("at most")
    );
    let entries: Map<String, Value> = (0..=MAX_ENTRIES).map(|index| (format!("m{index}"), json!("x"))).collect();
    assert!(validate_catalog(&Value::Object(entries), &definition()).is_err());
}

#[test]
fn the_bounds_are_the_published_schema_s() {
    let catalog: Value = serde_json::from_str(include_str!("../../../../schemas/schemas/definition-catalog/v0.json")).unwrap();
    let document: Value = serde_json::from_str(include_str!("../../../../schemas/schemas/extraction-document/v0.json")).unwrap();
    let forms = &catalog["$defs"]["nounForms"]["properties"]["other"];
    let noun = &catalog["$defs"]["noun"]["properties"];
    let bounds = [
        (&catalog["maxProperties"], MAX_ENTRIES),
        (&catalog["propertyNames"]["maxLength"], MAX_KEY_CHARS),
        (&catalog["patternProperties"]["^/"]["anyOf"][0]["maxLength"], MAX_TEXT_CHARS),
        (&forms["maxLength"], MAX_NOUN_WORD_CHARS),
        (&noun["gender"]["maxLength"], MAX_GRAMMAR_NAME_CHARS),
        (&noun["variants"]["maxProperties"], MAX_GRAMMAR_NAMES),
        (
            &document["properties"]["provenance"]["properties"]["definitionCatalogs"]["maxProperties"],
            MAX_CATALOGS,
        ),
    ];
    for (published, bound) in bounds {
        assert_eq!(published.as_u64(), Some(bound as u64));
    }
}

#[test]
fn recorded_catalogs_are_checked_by_locale() {
    let definition = definition();
    assert!(validate_catalogs(&json!({"es": {"/title": "Dependencias"}}), &definition).is_ok());
    assert!(validate_catalogs(&json!({"es_ES": {"/title": "Dependencias"}}), &definition).is_err());
    assert!(
        validate_catalogs(
            &json!({"es": {"/title": "Dependencias"}, "ES": {"/title": "Dependencias"}}),
            &definition
        )
        .is_err()
    );
    let error = validate_catalogs(&json!({"es": {"/description": "x"}}), &definition).unwrap_err();
    assert!(
        format!("{error:#}").starts_with("provenance.definitionCatalogs.es/~1description: "),
        "{error:#}"
    );
}

#[test]
fn a_message_is_message_format_2_by_the_verdicts_the_renderer_sdk_reaches() {
    let fixture: Value = serde_json::from_str(include_str!("../../../../schemas/fixtures/message-syntax.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let verdict = syntax::check_message(case["source"].as_str().unwrap())
            .err()
            .map(|error| error.kind);
        assert_eq!(verdict, case["error"].as_str(), "{}", case["id"]);
    }
}

#[test]
fn a_reworded_message_that_isnt_message_format_2_is_reported_at_its_key_unless_recorded() {
    let (pointer, message) = failure(json!({"kit.summary.nothing": "{$count unchanged"}));
    assert_eq!(pointer, "/kit.summary.nothing");
    assert!(message.contains("isn't a MessageFormat 2 message"), "{message}");
    assert!(message.contains("(at character 9)"), "{message}");
    let (_, message) = failure(json!({"kit.summary.nothing": ".input {$x :string}\n.input {$x :integer}\n{{a}}"}));
    assert!(
        message.contains("declared twice") && message.contains("(at character 21)"),
        "{message}"
    );
    let recorded = json!({"es": {"kit.summary.nothing": "{$count unchanged"}});
    assert_eq!(validate_catalogs(&recorded, &definition()).unwrap(), recorded);
    let worded =
        json!({"kit.summary.nothing": ".input {$count :integer}\n.match $count\none {{{$count} sin cambios}}\n* {{{$count} sin cambios}}"});
    assert_eq!(validate_catalog(&worded, &definition()).unwrap(), worded);
}
