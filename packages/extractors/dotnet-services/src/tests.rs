use super::*;

#[test]
fn app_configuration_is_string_values_for_the_applications_own_keys() {
    assert!(app_configuration(&json!({"IdentityUrl": "http://localhost", "ConnectionStrings:Catalog": "Host=localhost"})).is_ok());
    let error = |value: Value| format!("{:#}", app_configuration(&value).unwrap_err());
    assert!(error(json!(["IdentityUrl"])).contains("must be an object"));
    assert!(error(json!({"Retries": 3})).contains("Retries must be a string"));
    assert!(error(json!({"ENVIRONMENT": "Production"})).contains("is a host setting"));
    assert!(error(json!({"": "x"})).contains("empty key"));
}

#[test]
fn a_relationships_ends_are_written_as_dotnet_writes_a_json_array() {
    assert_eq!(
        edge_id(
            "dependsOn",
            &["implementation:A:A.Greeter", "service:A:A.IRepository`1:unkeyed", "repository"]
        ),
        r#"edge:dependsOn:["implementation:A:A.Greeter","service:A:A.IRepository\u00601:unkeyed","repository"]"#
    );
    assert_eq!(
        edge_id("implements", &["k{\"a\":1}+<b>&'c'\\d\n\u{1}é😀", "x"]),
        r#"edge:implements:["k{\u0022a\u0022:1}\u002B\u003Cb\u003E\u0026\u0027c\u0027\\d\n\u0001\u00E9\uD83D\uDE00","x"]"#
    );
}

#[test]
fn ids_are_ordered_by_their_utf16_code_units_as_dotnet_orders_them() {
    // U+FF5E sorts after U+1F600 by its UTF-8 bytes, but before it by its UTF-16 code units (a surrogate pair).
    assert_eq!(ordinal("\u{ff5e}", "\u{1f600}"), std::cmp::Ordering::Greater);
    assert_eq!(ordinal("a", "b"), std::cmp::Ordering::Less);
}

#[test]
fn a_composition_that_names_a_stage_it_lacks_fails_naming_those_it_has() {
    let pipeline = defaults().after("conventions", [Stage::new("mine", |_| Ok(()))]);
    let error = build(Facts::default(), json!({}), &pipeline).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the pipeline was to run a stage after `conventions`, which it doesn't have; its stages are dotnet-di/registrations, dotnet-di/implementations, dotnet-di/dependencies, dotnet-di/limitations"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let pipeline = defaults()
        .before(
            "dotnet-di/registrations",
            [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
        )
        .after("conventions", [Stage::new("mine", |_| Ok(()))]);
    let error = build(Facts::default(), json!({}), &pipeline).unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage after `conventions`, which it doesn't have"),
        "{error:#}"
    );
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults()
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let error = format!("{:#}", build(Facts::default(), json!({}), &composition()).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn running_a_composition_reports_its_missing_stage_before_a_stage_an_extension_put_first() {
    let mut pipeline = defaults().after("conventions", [Stage::new("mine", |_| Ok(()))]);
    pipeline
        .0
        .insert(0, Stage::new("first", |_| anyhow::bail!("an earlier stage failed")));
    let error = format!("{:#}", pipeline.run(&mut Collection::new(Facts::default(), json!({}))).unwrap_err());
    assert!(error.contains("a stage after `conventions`, which it doesn't have"), "{error}");
}

#[test]
fn a_missing_stage_fails_before_the_facts_load() {
    // The snapshot is the crate's manifest, which isn't JSON: loading it fails, but the composition's failure comes first.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "services", "extractor": "dotnet-services", "inputs": {"snapshot": "Cargo.toml"}});
    let cx = || projections_extractor_sdk::testing::context(root, definition.clone());
    let loaded = format!("{:#}", collect(&cx(), defaults()).unwrap_err());
    assert!(!loaded.contains("which it doesn't have"), "{loaded}");
    let error = format!(
        "{:#}",
        collect(&cx(), defaults().after("conventions", [Stage::new("mine", |_| Ok(()))])).unwrap_err()
    );
    assert!(error.contains("a stage after `conventions`, which it doesn't have"), "{error}");
}

/// The facts of a `Greeter` that a constructor asks an `IClock` of, each registered by its type.
fn greeter() -> Facts {
    let parameter = Parameter {
        name: Some("clock".into()),
        position: 0,
        optional: false,
        key: Some(UNKEYED.into()),
        r#type: "A:A.IClock".into(),
        definition: None,
        collection: false,
    };
    let facts = |name: &str, constructors: Option<Vec<Vec<Parameter>>>| TypeFacts {
        label: format!("A.{name}"),
        name: name.into(),
        namespace: Some("A".into()),
        assembly: "A".into(),
        open_generic: false,
        base_types: vec![],
        interfaces: vec![],
        attributes: vec![],
        constructors,
    };
    Facts {
        registrations: vec![
            Registration::of_type("A:A.IClock", "Singleton", "A:A.Clock"),
            Registration::of_type("A:A.IGreeter", "Scoped", "A:A.Greeter"),
        ],
        types: [
            ("A:A.IClock".to_owned(), facts("IClock", None)),
            ("A:A.Clock".to_owned(), facts("Clock", Some(vec![vec![]]))),
            ("A:A.IGreeter".to_owned(), facts("IGreeter", None)),
            ("A:A.Greeter".to_owned(), facts("Greeter", Some(vec![vec![parameter]]))),
        ]
        .into(),
    }
}

/// The IDs of `extraction`'s relationships of `kind`, after checking that each relationship's ends are drawn.
fn relationships(extraction: &Value, kind: &str) -> Vec<String> {
    let entities: Vec<&Value> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| &entity["id"])
        .collect();
    let relationships = extraction["relationships"].as_array().unwrap();
    for relationship in relationships {
        assert!(
            entities.contains(&&relationship["from"]),
            "{relationship} is from an entity that isn't drawn"
        );
        assert!(
            entities.contains(&&relationship["to"]),
            "{relationship} is to an entity that isn't drawn"
        );
    }
    relationships
        .iter()
        .filter(|relationship| relationship["kind"] == kind)
        .map(|relationship| relationship["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn what_a_stage_removes_serves_and_draws_nothing_after_it() {
    let clock = service_id("A:A.IClock", UNKEYED);
    let built_in = build(greeter(), json!({}), &defaults()).unwrap();
    assert_eq!(relationships(&built_in, DEPENDS_ON).len(), 1);

    // A service a stage removes serves no constructor, so the one that asks for it can't be called.
    let removed = clock.clone();
    let without_clock = defaults().before(
        STAGE_DEPENDENCIES,
        [Stage::new("no-clock", move |collection| {
            collection.remove(&removed);
            Ok(())
        })],
    );
    let extraction = build(greeter(), json!({}), &without_clock).unwrap();
    assert!(relationships(&extraction, DEPENDS_ON).is_empty());
    assert_eq!(extraction["metadata"][UNCONSTRUCTABLE_IMPLEMENTATIONS], json!(["A:A.Greeter"]));

    // Registered again, it is drawn again, and serves again.
    let (removed, clock_type) = (clock.clone(), "A:A.Clock");
    let again = defaults().before(
        STAGE_IMPLEMENTATIONS,
        [Stage::new("clock-again", move |collection| {
            collection.remove(&removed);
            collection.register(Registration::of_type("A:A.IClock", "Singleton", clock_type))?;
            Ok(())
        })],
    );
    let extraction = build(greeter(), json!({}), &again).unwrap();
    assert_eq!(relationships(&extraction, DEPENDS_ON).len(), 1);
    assert!(
        extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entity| entity["id"] == clock)
    );

    // Without the implementations it would draw them from, it draws no dependencies.
    let extraction = build(greeter(), json!({}), &defaults().without(STAGE_IMPLEMENTATIONS)).unwrap();
    assert!(relationships(&extraction, DEPENDS_ON).is_empty());
}
