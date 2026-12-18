use super::*;
use serde_json::json;

fn facts(tables: serde_json::Value) -> Facts {
    Facts::from_value(json!({"tables": tables, "entityTypes": {}})).unwrap()
}

fn table(name: &str) -> serde_json::Value {
    json!({"name": name, "schema": null, "comment": null, "keys": [], "indexes": [], "checks": [], "foreignKeys": [],
        "entityTypes": [], "columns": [{"name": "Id", "data": {"type": "INTEGER"}, "mappings": []}]})
}

#[test]
fn ids_are_json_as_dotnet_writes_it() {
    assert_eq!(table_id(None, "items"), r#"table:[null,"items"]"#);
    assert_eq!(table_id(Some("dbo"), "a+b<c>"), r#"table:["dbo","a\u002Bb\u003Cc\u003E"]"#);
    assert_eq!(column_id(r#"table:[null,"t"]"#, "naïve"), r#"table:[null,"t"]:column:"na\u00EFve""#);
    assert_eq!(
        edge_id("contains", r#"table:[null,"t"]"#, "x\\y"),
        r#"edge:contains:["table:[null,\u0022t\u0022]","x\\y"]"#
    );
    assert_eq!(json_string("😀\n'"), r#""\uD83D\uDE00\n\u0027""#);
}

#[test]
fn a_column_without_a_type_fails() {
    let mut untyped = table("items");
    untyped["columns"][0]["data"] = json!({});
    let error = build(facts(json!([untyped])), &defaults()).unwrap_err();
    assert_eq!(format!("{error:#}"), "Every EF Core column must have data.type");
}

#[test]
fn a_composition_naming_a_missing_pass_fails_listing_its_passes() {
    let error = build(facts(json!([table("items")])), &defaults().without("views")).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the composition was to run a pass without `views`, which it doesn't have; its passes are tables, keys, indexes, checks, relations, limitations"
    );
}
