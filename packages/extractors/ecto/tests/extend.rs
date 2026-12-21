//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema macros composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its macros
//! are the example the README's "Extending" section shows.

use projections_extractor_ecto::{Arg, Macro, Options, Pipeline, STAGE_SCHEMAS, Stage, defaults, extract};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const SCHEMA: &str = r#"defmodule Shop.Accounts.User do
  use Ecto.Schema
  import Shop.Fields

  schema "users" do
    field :email, :string
    money :balance
    soft_delete()
    timestamps()
  end
end
"#;

/// The team's macros: `money :name` stores an amount and its currency in two columns, and `soft_delete()` adds the
/// column every soft-deleted table has.
fn macros() -> Stage {
    Stage::new("macros", |database| {
        database.dsl.define(
            "money",
            Macro::new(|reader, schema, call, within| {
                let Some(Arg::Positional(name)) = call.args.first() else { return };
                let Some(name) = name.atom() else { return };
                let fields = format!("field :{name}_amount, :decimal\nfield :{name}_currency, :string");
                if reader.expand(schema, call.statement, &fields, within).is_err() {
                    schema.unread.push((call.statement.line, call.statement.compact()));
                }
            }),
        );
        database.dsl.define(
            "soft_delete",
            Macro::new(|reader, schema, call, within| {
                if reader
                    .expand(schema, call.statement, "field :deleted_at, :utc_datetime", within)
                    .is_err()
                {
                    schema.unread.push((call.statement.line, call.statement.compact()));
                }
            }),
        );
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).before(STAGE_SCHEMAS, [macros()])
}

/// The entities `pipeline` draw of an application whose schema is `SCHEMA`, by ID.
fn entities(pipeline: Pipeline) -> Map<String, Value> {
    entities_of(SCHEMA, pipeline)
}

/// The entities `pipeline` draw of an application whose only schema is `source`, by ID.
fn entities_of(source: &str, pipeline: Pipeline) -> Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("lib/shop/accounts")).unwrap();
    fs::write(root.path().join("lib/shop/accounts/user.ex"), source).unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

/// The column `name` of `users`.
fn column(entities: &Map<String, Value>, name: &str) -> Option<Value> {
    entities
        .values()
        .find(|entity| entity["kind"] == "column" && entity["label"] == name)
        .cloned()
}

#[test]
fn a_teams_schema_macros_compose_on_the_default() {
    let built_in = entities(defaults(&Options::default()));
    let extended = entities(compose());

    // The built-in can't know the macros: it lists them in the table's unread statements.
    let table = |entities: &Map<String, Value>| entities.values().find(|entity| entity["kind"] == "table").cloned().unwrap();
    assert_eq!(
        table(&built_in)["data"]["unread"].as_array().map(Vec::len),
        Some(2),
        "{}",
        table(&built_in)
    );
    assert!(
        table(&extended)["data"].get("unread").is_none_or(|unread| unread == &json!([])),
        "{}",
        table(&extended)
    );

    for (name, r#type, line) in [
        ("balance_amount", ":decimal", 7),
        ("balance_currency", ":string", 7),
        ("deleted_at", ":utc_datetime", 8),
    ] {
        assert!(column(&built_in, name).is_none(), "{name}");
        let column = column(&extended, name).unwrap_or_else(|| panic!("no {name} in {:?}", extended.keys()));
        assert_eq!(column["data"]["type"], r#type, "{name}");
        assert_eq!(column["evidence"][0]["location"]["line"], line, "{name}");
    }

    // Everything else the built-in draws is there, as the built-in draws it (the table but its unread statements).
    for (id, entity) in &built_in {
        let mut found = extended.get(id).cloned().unwrap_or_else(|| panic!("no {id}"));
        let mut expected = entity.clone();
        if entity["kind"] == "table" {
            for value in [&mut found, &mut expected] {
                value["data"].as_object_mut().unwrap().remove("unread");
            }
        }
        assert_eq!(found, expected, "{id}");
    }
}

#[test]
fn an_ecto_macro_under_a_house_name_means_the_same() {
    let schema = SCHEMA.replace("    money :balance\n    soft_delete()\n", "    references :owner, Shop.Owner\n");
    let alias = Stage::new("alias", |database| {
        let belongs_to = database.dsl.get("belongs_to").cloned().unwrap();
        database.dsl.define("references", belongs_to);
        Ok(())
    });
    let original = entities_of(&schema.replace("references", "belongs_to"), defaults(&Options::default()));
    let aliased = entities_of(&schema, defaults(&Options::default()).before(STAGE_SCHEMAS, [alias]));

    let owner_id = column(&aliased, "owner_id").unwrap_or_else(|| panic!("no owner_id in {:?}", aliased.keys()));
    assert_eq!(owner_id["data"], column(&original, "owner_id").unwrap()["data"]);
    assert!(column(&aliased, "owner").is_none());
    assert_eq!(aliased.keys().collect::<Vec<_>>(), original.keys().collect::<Vec<_>>());
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| defaults(&Options::default()).after("tables", [macros()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `tables`")
            && error.contains("ecto-schema/files, ecto-schema/schemas, ecto-schema/migrations, ecto-schema/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| {
        defaults(&Options::default())
            .before(
                "ecto-schema/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("tables", [macros()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `tables`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
