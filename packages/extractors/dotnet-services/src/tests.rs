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
fn a_composition_that_names_a_pass_it_lacks_fails_naming_those_it_has() {
    let passes = defaults().after("conventions", [Pass::new("mine", |_| Ok(()))]);
    let error = build(Facts::default(), json!({}), &passes).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the composition was to run a pass after `conventions`, which it doesn't have; its passes are registrations, implementations, dependencies, limitations"
    );
}
