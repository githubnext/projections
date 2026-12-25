//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_sql_ddl::sqlparser::ast::Statement as Sql;
use projections_extractor_sql_ddl::{Apply, Handler, Options, Pipeline, STAGE_APPLY, Stage, apply_stage, defaults, extract};
use serde_json::{Map, Value, json};
use std::fs;

const CUSTOMERS: &str = "-- @owner growth
CREATE TABLE customers (
    id bigserial PRIMARY KEY,
    email text NOT NULL UNIQUE, -- @pii
    -- @pii
    name text NOT NULL,
    plan text NOT NULL DEFAULT 'free'
);
";

const AUDIT: &str = "CREATE TABLE audit_log (id bigserial PRIMARY KEY, customer_id bigint REFERENCES customers);
SELECT create_audit_trigger('customers');
";

/// The team's conventions: `-- @owner <team>` above a table names its owner, and `-- @pii` beside a column marks it as
/// personal data.
fn tags() -> Stage {
    Stage::new("tags", |database| {
        for table in &mut database.schema.tables {
            let owner = table.comments.iter().find_map(|c| c.strip_prefix("@owner ")).map(str::to_owned);
            if let Some(owner) = owner {
                table.data.insert("owner".into(), json!(owner));
            }
            for column in &mut table.columns {
                if column.comments.iter().any(|c| c == "@pii") {
                    column.options.insert("pii".into(), json!(true));
                }
            }
        }
        Ok(())
    })
}

/// `SELECT create_audit_trigger('<table>')` is the team's helper that audits a table: read as the table's `audited`.
fn audit_triggers() -> Handler {
    Box::new(|schema, statement, _source| {
        let Some(Sql::Query(_)) = &statement.ast else { return false };
        let text = statement.tokens.text(0, statement.tokens.len() - 1);
        let Some(table) = text
            .strip_prefix("SELECT create_audit_trigger('")
            .and_then(|t| t.strip_suffix("')"))
        else {
            return false;
        };
        match schema.table_mut(table) {
            Some(table) => {
                table.data.insert("audited".into(), json!(true));
                true
            }
            None => false,
        }
    })
}

/// The conventions on top of the built-in: its apply stage made with the team's handler, and the tags read after it.
fn compose(options: &Options) -> Pipeline {
    let apply = Apply {
        handlers: vec![audit_triggers()],
        ..Apply::default()
    };
    defaults(options)
        .replace(STAGE_APPLY, apply_stage(options.exclude.clone(), apply))
        .after(STAGE_APPLY, [tags()])
}

fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    let migrations = root.path().join("db/migrations");
    fs::create_dir_all(&migrations).unwrap();
    fs::write(migrations.join("001_customers.sql"), CUSTOMERS).unwrap();
    fs::write(migrations.join("002_audit.sql"), AUDIT).unwrap();
    let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

fn entities(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_schema_conventions_compose_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    // The built-in doesn't read the team's helper: SELECT is a statement it passes over.
    assert_eq!(entities(&built_in)["table:customers"]["data"], json!({}));
    let tables = entities(&extended);
    assert_eq!(tables["table:customers"]["data"], json!({"owner": "growth", "audited": true}));
    assert_eq!(tables["column:table%3Acustomers/email"]["data"]["pii"], true);
    assert_eq!(tables["column:table%3Acustomers/name"]["data"]["pii"], true);
    assert_eq!(tables["column:table%3Acustomers/plan"]["data"].get("pii"), None);

    // Everything else the built-in draws is there, as the built-in draws it.
    let changed = ["table:customers", "column:table%3Acustomers/email", "column:table%3Acustomers/name"];
    for (id, entity) in entities(&built_in).iter().filter(|(id, _)| !changed.contains(&id.as_str())) {
        assert_eq!(tables.get(id), Some(entity), "{id}");
    }
    assert_eq!(built_in["relationships"], extended["relationships"]);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("migrations", [tags()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `migrations`")
            && error.contains("sql-schema/files, sql-schema/dialect, sql-schema/apply, sql-schema/types, sql-schema/tables"),
        "{error}"
    );
}

#[test]
fn external_constraint_literals_and_finished_index_data_keep_the_public_shape() {
    use projections_extractor_sql_ddl::{Constraint, Dialect, Origin, Rules, read};

    let mut constraint = Constraint {
        kind: "unique",
        name: Some("ix".to_owned()),
        columns: vec!["id".to_owned()],
        origin: Origin::new("schema.sql", 2),
        data: Map::new(),
    };
    constraint.data.insert("custom".to_owned(), json!(true));
    assert_eq!(projections_extractor_sql_ddl::model::constraint(&constraint).data["custom"], true);

    let schema = read(
        &[(
            "schema.sql".to_owned(),
            "CREATE TABLE t (id int);\nCREATE UNIQUE INDEX ix ON t(id);".to_owned(),
        )],
        Dialect::MsSql,
        &Rules::default(),
    );
    let index = &schema.table("t").unwrap().constraints[0];
    assert_eq!(index.kind, "unique");
    assert!(index.data.is_empty(), "{:?}", index.data);
    assert_eq!(
        projections_extractor_sql_ddl::model::constraint(index).data,
        Map::from_iter([("databaseName".to_owned(), json!("ix"))])
    );
}
