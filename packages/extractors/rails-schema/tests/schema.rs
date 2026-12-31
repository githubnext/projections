//! The schema reader against Rails schema files: Active Record 7.1's
//! PostgreSQL dump (`fixtures/storefront`) and a Rails 6 MySQL one
//! (`fixtures/legacy`), a migration's before and after, and discovery. It runs
//! the built-in's Ruby program with this machine's Ruby 3.3 or newer, as an
//! extraction does.

use anyhow::Result;
use projections_extractor_rails_schema::collect;
use projections_extractor_sdk::{Context, Diagnostic, Failed, Summaries, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A context examining `root`, which lists `files`, with this process's `PATH`, running tools.
fn context(root: &Path, definition: Value, files: Vec<String>) -> Context {
    let path = std::env::var("PATH").unwrap_or_default();
    testing::context(root, definition)
        .with_files(files)
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout))
}

/// The extraction of `files` (path, source), each a schema file `inputs.schemas` names, without inflections.
fn extract(files: &[(String, String)]) -> Result<Value> {
    let root = tempfile::tempdir().unwrap();
    for (path, source) in files {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    let names: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {"schemas": names}});
    collect(&context(root.path(), definition, names))
}

fn extracted(relative: &str) -> Value {
    let source = fs::read_to_string(fixtures().join(relative)).unwrap();
    extract(&[(relative.to_owned(), source)]).unwrap()
}

fn from_source(source: &str) -> Value {
    extract(&[("db/schema.rb".to_owned(), source.to_owned())]).unwrap()
}

fn entities(extraction: &Value) -> BTreeMap<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["id"].as_str().unwrap().to_owned(), e.clone()))
        .collect()
}

fn relationships(extraction: &Value) -> Vec<(String, String, String)> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["kind"].as_str().unwrap().into(),
                r["from"].as_str().unwrap().into(),
                r["to"].as_str().unwrap().into(),
            )
        })
        .collect()
}

/// A column's shown type, nullability, primary key flag and default.
fn column(entities: &BTreeMap<String, Value>, table: &str, name: &str) -> (String, bool, bool, Value) {
    let data = &entities[&format!("column:table%3A%2F{table}/{name}")]["data"];
    (
        data["type"].as_str().unwrap().to_owned(),
        data["nullable"] == true,
        data["primaryKey"] == true,
        data["default"].clone(),
    )
}

#[test]
fn reads_a_rails_7_postgresql_schema() {
    let extraction = extracted("storefront/db/schema.rb");
    assert_eq!(extraction["metadata"]["skipped"], json!([]));
    assert_eq!(
        extraction["metadata"]["schemaVersions"][0],
        json!({"source":"storefront/db/schema.rb","format":"7.1","version":"20240918101500"})
    );
    let entities = entities(&extraction);
    let kinds = |kind: &str| entities.values().filter(|e| e["kind"] == kind).count();
    assert_eq!((kinds("table"), kinds("column"), kinds("enum"), entities.len()), (8, 52, 1, 85));
    let extensions: Vec<&str> = extraction["metadata"]["extensions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(extensions, ["citext", "pgcrypto", "plpgsql"]);
    let expected = [
        ("accounts", "id", ("uuid", false, true, json!({"sql":"gen_random_uuid()"}))),
        ("accounts", "name", ("string(120)", false, false, Value::Null)),
        ("accounts", "roles", ("string[]", false, false, json!([]))),
        ("accounts", "preferences", ("jsonb", false, false, json!({}))),
        ("accounts", "confirmed_at", ("datetime", true, false, Value::Null)),
        ("accounts", "display_name", ("string", true, false, Value::Null)),
        ("accounts", "created_at", ("datetime(6)", false, false, Value::Null)),
        ("orders", "id", ("bigint", false, true, Value::Null)),
        ("orders", "status", ("order_status", false, false, json!("pending"))),
        ("orders", "total", ("decimal(12,2)", false, false, json!("0.0"))),
        (
            "orders",
            "placed_at",
            ("datetime(6)", false, false, json!({"sql":"CURRENT_TIMESTAMP"})),
        ),
        ("product_tags", "product_id", ("bigint", false, true, Value::Null)),
        ("product_tags", "tag", ("string", false, true, Value::Null)),
        ("line_items", "quantity", ("integer", false, false, json!(1))),
    ];
    for (table, name, (ty, nullable, key, default)) in expected {
        assert_eq!(
            column(&entities, table, name),
            (ty.to_owned(), nullable, key, default),
            "{table}.{name}"
        );
    }
    assert!(!entities.contains_key("column:table%3A%2Fschema_notes/id"));
    let virtual_column = &entities["column:table%3A%2Faccounts/display_name"]["data"];
    assert_eq!(
        (&virtual_column["virtual"], &virtual_column["stored"]),
        (&json!(true), &json!(true))
    );
    let index = &entities["constraint:table%3A%2Faccounts/unique/index_accounts_on_lower_email"]["data"];
    assert_eq!(
        (&index["expression"], &index["columns"]),
        (&json!("lower((email)::text)"), &json!([]))
    );
    assert_eq!(
        entities["constraint:table%3A%2Faccounts/index/index_accounts_on_preferences"]["data"]["using"],
        "gin"
    );
    assert_eq!(
        entities["constraint:table%3A%2Faccounts/check/accounts_name_present"]["data"]["expression"],
        "char_length(name::text) > 0"
    );
    assert_eq!(
        entities["constraint:table%3A%2Forders/index/index_orders_on_status_open"]["data"]["where"],
        "((status)::text <> 'cancelled'::text)"
    );
    assert_eq!(
        entities["constraint:table%3A%2Fproduct_tags/primary-key/%5B%22product_id%22%2C%22tag%22%5D"]["data"]["columns"],
        json!(["product_id", "tag"])
    );
    let blob_key = &entities["constraint:table%3A%2Factive_storage_attachments/foreign-key/%5B%22blob_id%22%5D/table%3A%2Factive_storage_blobs"]
        ["data"];
    assert_eq!(
        (&blob_key["columns"], &blob_key["references"]),
        (&json!(["blob_id"]), &json!(["id"]))
    );
    let order_key = &entities["constraint:table%3A%2Fline_items/foreign-key/%5B%22order_id%22%5D/table%3A%2Forders"]["data"];
    assert_eq!(order_key["onDelete"], "cascade");
    let relationships = relationships(&extraction);
    assert!(relationships.contains(&(
        "foreign-key".into(),
        "column:table%3A%2Forders/account_id".into(),
        "column:table%3A%2Faccounts/id".into()
    )));
    assert!(relationships.contains(&(
        "enum-type".into(),
        "column:table%3A%2Forders/status".into(),
        "enum:order_status".into()
    )));
    assert_eq!(
        entities["enum:order_status"]["data"]["values"],
        json!(["pending", "paid", "shipped", "cancelled"])
    );
    assert_eq!(entities["table:/accounts"]["data"]["comment"], "A customer or a business");
    assert_eq!(entities["column:table%3A%2Faccounts/email"]["evidence"][0]["location"]["line"], 44);
}

#[test]
fn reads_a_rails_6_mysql_schema_with_its_own_defaults() {
    let entities = entities(&extracted("legacy/db/schema.rb"));
    assert_eq!(column(&entities, "people", "id"), ("integer".into(), false, true, Value::Null));
    // Before Rails 7, a datetime without precision has none.
    assert_eq!(column(&entities, "people", "created_at").0, "datetime");
    assert_eq!(column(&entities, "categories", "created_at").0, "datetime(6)");
    assert_eq!(
        column(&entities, "categories", "position"),
        ("integer(2)".into(), true, false, json!(0))
    );
    assert_eq!(entities["column:table%3A%2Fcategories/position"]["data"]["unsigned"], true);
    assert_eq!(entities["column:table%3A%2Fpeople/bio"]["data"]["size"], "medium");
    let fulltext = &entities["constraint:table%3A%2Fpeople/index/index_people_on_name"]["data"];
    assert_eq!((&fulltext["indexType"], &fulltext["length"]), (&json!("fulltext"), &json!(20)));
    assert!(entities.contains_key("constraint:table%3A%2Fpeople/foreign-key/%5B%22category_id%22%5D/table%3A%2Fcategories"));
    assert_eq!(
        entities["table:/people"]["data"]["options"],
        "ENGINE=InnoDB DEFAULT CHARSET=utf8mb4"
    );
}

const BEFORE: &str = r#"ActiveRecord::Schema[7.1].define(version: 2024_05_01_000000) do
  create_table "licenses", force: :cascade do |t|
    t.string "key", limit: 100, null: false
    t.string "email", null: false
    t.datetime "created_at", null: false
    t.index ["key"], name: "index_licenses_on_key", unique: true
  end
end
"#;

const AFTER: &str = r#"ActiveRecord::Schema[7.1].define(version: 2024_06_12_093000) do
  create_table "licenses", force: :cascade do |t|
    t.string "key", limit: 200, null: false
    t.string "email"
    t.bigint "user_id"
    t.datetime "created_at", null: false
    t.index ["key"], name: "index_licenses_on_key", unique: true
    t.index ["user_id"], name: "index_licenses_on_user_id"
  end

  create_table "users", force: :cascade do |t|
    t.string "email", null: false
    t.datetime "created_at", null: false
    t.datetime "updated_at", null: false
    t.index ["email"], name: "index_users_on_email", unique: true
  end

  add_foreign_key "licenses", "users"
end
"#;

#[test]
fn a_migration_reads_as_added_and_changed_schema() {
    let (before, after) = (entities(&from_source(BEFORE)), entities(&from_source(AFTER)));
    let added: Vec<&String> = after.keys().filter(|id| !before.contains_key(*id)).collect();
    assert_eq!(
        added,
        [
            "column:table%3A%2Flicenses/user_id",
            "column:table%3A%2Fusers/created_at",
            "column:table%3A%2Fusers/email",
            "column:table%3A%2Fusers/id",
            "column:table%3A%2Fusers/updated_at",
            "constraint:table%3A%2Flicenses/foreign-key/%5B%22user_id%22%5D/table%3A%2Fusers",
            "constraint:table%3A%2Flicenses/index/index_licenses_on_user_id",
            "constraint:table%3A%2Fusers/primary-key/%5B%22id%22%5D",
            "constraint:table%3A%2Fusers/unique/index_users_on_email",
            "table:/users",
        ]
    );
    let changed = |id: &str| before[id]["data"] != after[id]["data"];
    assert!(changed("column:table%3A%2Flicenses/key"), "a limit change is a type change");
    assert_eq!(after["column:table%3A%2Flicenses/key"]["data"]["type"], "string(200)");
    assert!(changed("column:table%3A%2Flicenses/email"), "made optional");
    assert!(!changed("column:table%3A%2Flicenses/created_at"));
    assert!(!changed("table:/licenses"), "the schema version is metadata, not the table");
}

#[test]
fn lists_statements_it_does_not_read() {
    let extraction = from_source(
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"a\" do |t|\n    t.string \"x\"\n    t.string \"y\" if ENV[\"Y\"]\n  end\n  execute \"CREATE FUNCTION f() ...\"\n  create_function :f, sql_definition: <<-SQL\n    SELECT 1\n  SQL\nend\n",
    );
    let skipped: Vec<(i64, &str)> = extraction["metadata"]["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["line"].as_i64().unwrap(), s["text"].as_str().unwrap()))
        .collect();
    assert_eq!(
        skipped,
        [
            (4, "t.string \"y\" if ENV[\"Y\"]"),
            (6, "execute \"CREATE FUNCTION f() ...\""),
            (7, "create_function :f, sql_definition: <<-SQL")
        ]
    );
}

#[test]
fn rejects_files_that_are_not_schemas() {
    // Each fails in the built-in's own words, its first error at the schema file.
    let failed = |source: &str| Failed::summarized(&extract(&[("db/schema.rb".into(), source.into())]).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed("puts 1\n"),
        Failed {
            summary: "A schema file has no ActiveRecord::Schema.define block: name the schema files to read with inputs.schemas".into(),
            first: Some(Diagnostic::new("it isn't a Rails schema file").at("db/schema.rb", None)),
            words: Vec::new(),
        }
    );
    assert_eq!(
        failed("ActiveRecord::Schema.define do\n  add_foreign_key \"a\", \"b\"\nend\n"),
        Failed {
            summary: "A schema file adds a foreign key to a table it doesn't create: fix the schema, or dump it again".into(),
            first: Some(Diagnostic::new("adds a foreign key to a, which the schema doesn't create").at("db/schema.rb", Some(2))),
            words: Vec::new(),
        }
    );
    assert_eq!(
        failed("ActiveRecord::Schema.define do\n  create_table \"a\" do |t|\nend\n"),
        Failed {
            summary: "A schema file doesn't parse as Ruby: fix it, or dump the schema again".into(),
            first: Some(Diagnostic::new("this block is never closed").at("db/schema.rb", Some(1))),
            words: Vec::new(),
        }
    );
}

#[test]
fn discovers_an_applications_databases_and_inflections() {
    let root = tempfile::tempdir().unwrap();
    let write = |path: &str, source: &str| {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    };
    write(
        "web/db/schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"cacti\"\n  create_table \"pots\" do |t|\n    t.bigint \"cactus_id\"\n  end\n  add_foreign_key \"pots\", \"cacti\"\nend\n",
    );
    write(
        "web/db/queue_schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"solid_queue_jobs\"\nend\n",
    );
    write("web/test/dummy/db/schema.rb", "not ruby at all (\n");
    write(
        "web/config/initializers/inflections.rb",
        "ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.irregular \"cactus\", \"cacti\"\nend\n",
    );
    let files = [
        "web/config/initializers/inflections.rb",
        "web/db/queue_schema.rb",
        "web/db/schema.rb",
        "web/test/dummy/db/schema.rb",
    ];
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let cx = context(root.path(), definition, files.iter().map(|f| f.to_string()).collect());
    let extraction = collect(&cx).unwrap();
    let entities = entities(&extraction);
    assert!(entities.contains_key("table:queue/solid_queue_jobs"));
    assert_eq!(entities["table:queue/solid_queue_jobs"]["data"]["database"], "queue");
    assert!(entities.contains_key("constraint:table%3A%2Fpots/foreign-key/%5B%22cactus_id%22%5D/table%3A%2Fcacti"));
    assert_eq!(extraction["metadata"]["inflections"], "web/config/initializers/inflections.rb");

    write("api/db/schema.rb", "ActiveRecord::Schema.define do\nend\n");
    let mut files = files.map(str::to_owned).to_vec();
    files.push("api/db/schema.rb".into());
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let error = collect(&context(root.path(), definition, files.clone())).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "The repository has more than one Rails application: select one's schema with inputs.schema"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("The applications' schemas are api/db/schema.rb, web/db/schema.rb"))
    );
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {"schema": "api/db/schema.rb"}});
    let extraction = collect(&context(root.path(), definition, files)).unwrap();
    assert_eq!(extraction["entities"], json!([]));
}

/// Entities by ID without their evidence, whose lines differ between files.
fn declared(extraction: &Value) -> BTreeMap<String, Value> {
    entities(extraction)
        .into_iter()
        .map(|(id, mut entity)| {
            entity.as_object_mut().unwrap().remove("evidence");
            (id, entity)
        })
        .collect()
}

#[test]
fn a_structure_sql_reads_as_the_equivalent_schema_rb() {
    let ruby = extracted("storefront/db/schema.rb");
    let sql = extracted("storefront-sql/db/structure.sql");
    assert_eq!(sql["metadata"]["skipped"], json!([]));
    assert_eq!(
        sql["metadata"]["schemaVersions"][0],
        json!({"source":"storefront-sql/db/structure.sql","format":null,"version":"20240918101500","dialect":"postgresql"})
    );
    let (ruby_entities, mut sql_entities) = (declared(&ruby), declared(&sql));
    // pg_dump writes a check as PostgreSQL deparses it; schema.rb has Rails' pretty-printed form.
    let check = "constraint:table%3A%2Faccounts/check/accounts_name_present";
    assert_eq!(sql_entities[check]["data"]["expression"], "char_length((name)::text) > 0");
    sql_entities.get_mut(check).unwrap()["data"]["expression"] = ruby_entities[check]["data"]["expression"].clone();
    assert_eq!(sql_entities.keys().collect::<Vec<_>>(), ruby_entities.keys().collect::<Vec<_>>());
    for (id, entity) in &ruby_entities {
        assert_eq!(&sql_entities[id], entity, "{id}");
    }
    let ids = |extraction: &Value| -> Vec<String> {
        let mut ids: Vec<String> = extraction["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&sql), ids(&ruby));
    assert_eq!(
        entities(&sql)["column:table%3A%2Forders/status"]["evidence"][0],
        json!({"kind":"rails-schema","source":"storefront-sql/db/structure.sql","location":{"line":180}})
    );
}

const DUMP: &str = r#"SET statement_timeout = 0;
CREATE FUNCTION public.touch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$;
CREATE TABLE public.authors (id integer NOT NULL, name text NOT NULL);
CREATE SEQUENCE public.authors_id_seq AS integer START WITH 1;
ALTER SEQUENCE public.authors_id_seq OWNED BY public.authors.id;
ALTER TABLE ONLY public.authors ALTER COLUMN id SET DEFAULT nextval('public.authors_id_seq'::regclass);
CREATE TABLE public.books (
    id bigint NOT NULL,
    author_id integer,
    editor_id integer,
    isbn character varying(13),
    serial_number bigint NOT NULL,
    title text,
    published_on date DEFAULT ('now'::text)::date
);
ALTER TABLE ONLY public.books ALTER COLUMN serial_number SET DEFAULT nextval('public.books_serial_number_seq'::regclass);
ALTER TABLE ONLY public.authors ADD CONSTRAINT authors_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.books ADD CONSTRAINT books_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.books ADD CONSTRAINT books_isbn_unique UNIQUE (isbn);
CREATE INDEX index_books_on_title ON public.books USING btree (title text_pattern_ops) INCLUDE (isbn) WHERE (title IS NOT NULL);
CREATE TRIGGER books_touch BEFORE UPDATE ON public.books FOR EACH ROW EXECUTE FUNCTION public.touch();
ALTER TABLE public.books ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.books
    ADD CONSTRAINT fk_rails_0a1b2c3d4e FOREIGN KEY (author_id) REFERENCES public.authors(id) ON DELETE SET NULL ON UPDATE CASCADE NOT VALID;
ALTER TABLE ONLY public.books
    ADD CONSTRAINT books_editor_fk FOREIGN KEY (editor_id) REFERENCES public.authors(id) DEFERRABLE INITIALLY DEFERRED;
COMMENT ON COLUMN public.books.isbn IS 'ISBN-13';
CREATE VIEW public.prolific_authors AS
 SELECT authors.id,
    count(*) AS books
   FROM (public.authors
     JOIN public.books ON ((books.author_id = authors.id)))
  GROUP BY authors.id;
CREATE MATERIALIZED VIEW public.titles AS
 SELECT books.title
   FROM public.books
  WITH NO DATA;
INSERT INTO "schema_migrations" (version) VALUES
('20240102000000'),
('20231231000000');
"#;

fn from_sql(source: &str) -> Value {
    extract(&[("db/structure.sql".to_owned(), source.to_owned())]).unwrap()
}

#[test]
fn reads_a_dumps_keys_indexes_and_views_and_lists_the_statements_it_does_not() {
    let extraction = from_sql(DUMP);
    let entities = entities(&extraction);
    // A sequence makes integer Rails' serial, and a bigint other than the key bigserial.
    assert_eq!(column(&entities, "authors", "id"), ("serial".into(), false, true, Value::Null));
    assert_eq!(column(&entities, "books", "id"), ("bigint".into(), false, true, Value::Null));
    assert_eq!(column(&entities, "books", "serial_number").0, "bigserial");
    assert_eq!(column(&entities, "books", "published_on").3, json!({"sql":"('now'::text)::date"}));
    assert_eq!(entities["column:table%3A%2Fbooks/isbn"]["data"]["comment"], "ISBN-13");
    let author = &entities["constraint:table%3A%2Fbooks/foreign-key/%5B%22author_id%22%5D/table%3A%2Fauthors"]["data"];
    assert_eq!(
        (&author["onDelete"], &author["onUpdate"], &author["validate"], author.get("name")),
        (&json!("nullify"), &json!("cascade"), &json!(false), None)
    );
    let editor = &entities["constraint:table%3A%2Fbooks/foreign-key/%5B%22editor_id%22%5D/table%3A%2Fauthors"]["data"];
    assert_eq!(
        (&editor["name"], &editor["deferrable"]),
        (&json!("books_editor_fk"), &json!("deferred"))
    );
    assert!(relationships(&extraction).contains(&(
        "foreign-key".into(),
        "column:table%3A%2Fbooks/editor_id".into(),
        "column:table%3A%2Fauthors/id".into()
    )));
    assert_eq!(
        entities["constraint:table%3A%2Fbooks/unique/books_isbn_unique"]["data"]["columns"],
        json!(["isbn"])
    );
    let title = &entities["constraint:table%3A%2Fbooks/index/index_books_on_title"]["data"];
    assert_eq!(
        (&title["columns"], &title["opclass"], &title["include"], &title["where"]),
        (
            &json!(["title"]),
            &json!("text_pattern_ops"),
            &json!(["isbn"]),
            &json!("(title IS NOT NULL)")
        )
    );
    assert!(
        entities["view:/prolific_authors"]["data"]["definition"]
            .as_str()
            .unwrap()
            .starts_with("SELECT authors.id,\n    count(*) AS books")
    );
    assert_eq!(
        entities["view:/titles"]["data"],
        json!({"database":null,"definition":"SELECT books.title\n   FROM public.books","materialized":true})
    );
    assert_eq!(extraction["metadata"]["schemaVersions"][0]["version"], "20240102000000");
    let skipped: Vec<(i64, &str)> = extraction["metadata"]["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["line"].as_i64().unwrap(), s["text"].as_str().unwrap()))
        .collect();
    assert_eq!(
        skipped,
        [
            (
                2,
                "CREATE FUNCTION public.touch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$;"
            ),
            (
                21,
                "CREATE TRIGGER books_touch BEFORE UPDATE ON public.books FOR EACH ROW EXECUTE FUNCTION public.touch();"
            ),
            (22, "ALTER TABLE public.books ENABLE ROW LEVEL SECURITY;"),
        ]
    );
    let limitations = extraction["metadata"]["limitations"].as_array().unwrap();
    assert_eq!(
        limitations.last().unwrap(),
        "db/structure.sql: 3 statements aren't read (1 ALTER TABLE, 1 CREATE FUNCTION, 1 CREATE TRIGGER); metadata.skipped lists each."
    );
}

#[test]
fn reads_a_mysql_structure_dump() {
    let extraction = from_sql(
        "/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
DROP TABLE IF EXISTS `categories`;
CREATE TABLE `categories` (
  `id` int NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `position` smallint unsigned DEFAULT '0',
  `visible` tinyint(1) NOT NULL DEFAULT '1',
  `created_at` datetime(6) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `index_categories_on_name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
CREATE TABLE `people` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `name` varchar(100) DEFAULT NULL,
  `bio` mediumtext,
  `category_id` int DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `index_people_on_category_id` (`category_id`),
  FULLTEXT KEY `index_people_on_name` (`name`),
  CONSTRAINT `fk_rails_0a1b2c3d4e` FOREIGN KEY (`category_id`) REFERENCES `categories` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
INSERT INTO `schema_migrations` (version) VALUES ('20200101000000');
",
    );
    assert_eq!(extraction["metadata"]["skipped"], json!([]));
    assert_eq!(extraction["metadata"]["schemaVersions"][0]["dialect"], "mysql");
    let entities = entities(&extraction);
    assert_eq!(column(&entities, "categories", "id"), ("integer".into(), false, true, Value::Null));
    assert_eq!(column(&entities, "categories", "name").0, "string");
    assert_eq!(
        column(&entities, "categories", "position"),
        ("integer(2)".into(), true, false, json!(0))
    );
    assert_eq!(entities["column:table%3A%2Fcategories/position"]["data"]["unsigned"], true);
    assert_eq!(
        column(&entities, "categories", "visible"),
        ("boolean".into(), false, false, json!(true))
    );
    assert_eq!(column(&entities, "categories", "created_at").0, "datetime(6)");
    assert_eq!(
        column(&entities, "people", "name"),
        ("string(100)".into(), true, false, Value::Null)
    );
    assert_eq!(entities["column:table%3A%2Fpeople/bio"]["data"]["size"], "medium");
    assert_eq!(
        entities["constraint:table%3A%2Fcategories/unique/index_categories_on_name"]["data"]["columns"],
        json!(["name"])
    );
    assert!(entities.contains_key("constraint:table%3A%2Fpeople/index/index_people_on_category_id"));
    assert_eq!(
        entities["constraint:table%3A%2Fpeople/index/index_people_on_name"]["data"]["indexType"],
        "fulltext"
    );
    assert!(entities.contains_key("constraint:table%3A%2Fpeople/foreign-key/%5B%22category_id%22%5D/table%3A%2Fcategories"));
    assert!(entities.contains_key("constraint:table%3A%2Fpeople/primary-key/%5B%22id%22%5D"));
}

#[test]
fn reads_quoted_enums_array_nulls_omitted_reference_columns_and_every_version() {
    let extraction = from_sql(
        r#"-- A `backtick` in a comment isn't mysqldump's.
SELECT pg_catalog.set_config('search_path', '', false);
CREATE TYPE public."OrderStatus" AS ENUM ('open', 'closed');
CREATE UNLOGGED TABLE public.parents (
    code text NOT NULL,
    tags text[] DEFAULT '{NULL,"NULL",\NULL}'::text[],
    status public."OrderStatus",
    history public."OrderStatus"[]
);
ALTER TABLE ONLY public.parents ADD CONSTRAINT parents_pkey PRIMARY KEY (code);
COMMENT ON COLUMN public.parents.code IS 'The `code`';
CREATE TABLE public.children (id bigint NOT NULL, parent_code text REFERENCES public.parents);
INSERT INTO "schema_migrations" (version) VALUES ('20240102000000');
INSERT INTO "schema_migrations" (version) VALUES ('20231231000000');
"#,
    );
    let version = &extraction["metadata"]["schemaVersions"][0];
    assert_eq!(
        (&version["dialect"], &version["version"]),
        (&json!("postgresql"), &json!("20240102000000"))
    );
    let entities = entities(&extraction);
    assert_eq!(entities["table:/parents"]["data"]["unlogged"], true);
    assert_eq!(column(&entities, "parents", "tags").3, json!([null, "NULL", "NULL"]));
    for name in ["status", "history"] {
        let data = &entities[&format!("column:table%3A%2Fparents/{name}")]["data"];
        assert_eq!((&data["railsType"], &data["enum_type"]), (&json!("enum"), &json!("OrderStatus")));
    }
    assert_eq!(entities["column:table%3A%2Fparents/history"]["data"]["array"], true);
    // A reference without columns is to the referenced table's primary key.
    assert!(relationships(&extraction).contains(&(
        "foreign-key".into(),
        "column:table%3A%2Fchildren/parent_code".into(),
        "column:table%3A%2Fparents/code".into()
    )));
}

#[test]
fn keeps_mysql_table_options_as_schema_rb_does() {
    let extraction = from_sql(
        "CREATE TABLE `people` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci COMMENT='Everyone';
CREATE TABLE `logs` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  PRIMARY KEY (`id`)
) ENGINE=MyISAM DEFAULT CHARSET=latin1;
",
    );
    let entities = entities(&extraction);
    let people = &entities["table:/people"]["data"];
    assert_eq!(
        (&people["charset"], &people["collation"], &people["comment"], people.get("options")),
        (&json!("utf8mb4"), &json!("utf8mb4_0900_ai_ci"), &json!("Everyone"), None)
    );
    let logs = &entities["table:/logs"]["data"];
    assert_eq!((&logs["charset"], &logs["options"]), (&json!("latin1"), &json!("ENGINE=MyISAM")));
}

#[test]
fn follows_the_applications_schema_format_when_it_keeps_both_files() {
    let root = tempfile::tempdir().unwrap();
    let write = |path: &str, source: &str| {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    };
    write(
        "db/schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"from_ruby\"\nend\n",
    );
    write("db/structure.sql", "CREATE TABLE public.from_sql (id bigint NOT NULL);\n");
    let sources = |files: &[&str]| {
        let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
        let cx = context(root.path(), definition, files.iter().map(|f| f.to_string()).collect());
        // Discovered schema files are the subject; the format the application doesn't use isn't missing.
        let extraction = testing::extract(&cx, collect).unwrap();
        assert_eq!(extraction["presence"], "present");
        assert!(extraction.get("missingInputs").is_none(), "{extraction}");
        extraction["metadata"]["sources"].clone()
    };
    let both = ["config/application.rb", "db/schema.rb", "db/structure.sql"];
    // Without a format it can read, schema.rb.
    assert_eq!(sources(&both[1..]), json!(["db/schema.rb"]));
    write(
        "config/application.rb",
        "module Shop\n  class Application < Rails::Application\n    config.active_record.schema_format = :sql unless ENV[\"RUBY\"]\n  end\nend\n",
    );
    assert_eq!(sources(&both), json!(["db/schema.rb"]));
    // Nor inside a conditional block.
    write(
        "config/application.rb",
        "module Shop\n  class Application < Rails::Application\n    if ENV[\"USE_SQL\"]\n      config.active_record.schema_format = :sql\n    end\n  end\nend\n",
    );
    assert_eq!(sources(&both), json!(["db/schema.rb"]));
    write(
        "config/application.rb",
        "module Shop\n  class Application < Rails::Application\n    config.active_record.schema_format = :sql # pg_dump\n  end\nend\n",
    );
    assert_eq!(sources(&both), json!(["db/structure.sql"]));
    // An application with only db/structure.sql.
    assert_eq!(sources(&["db/structure.sql"]), json!(["db/structure.sql"]));
}

#[test]
fn a_schema_qualified_name_puts_its_item_in_that_namespace() {
    // With several PostgreSQL schemas, Rails dumps each name qualified by its schema.
    let entities = entities(&from_source(
        r#"ActiveRecord::Schema[8.1].define(version: 2026_01_05_090000) do
  create_schema "billing"
  create_enum "billing.invoice_state", ["draft", "sent"]
  create_table "billing.invoices", force: :cascade do |t|
    t.bigint "customer_id", null: false
  end
  create_table "customers", force: :cascade do |t|
    t.string "name"
  end
  add_foreign_key "billing.invoices", "customers"
end
"#,
    ));
    let namespace = |id: &str| entities[id]["data"].get("namespace").cloned();
    assert_eq!(namespace("table:/billing.invoices"), Some(json!("billing")));
    assert_eq!(namespace("enum:billing.invoice_state"), Some(json!("billing")));
    assert_eq!(namespace("table:/customers"), None);
}

#[test]
fn a_structure_sql_enum_is_in_the_schema_its_identifiers_name() {
    let extraction = extract(&[(
        "db/structure.sql".to_owned(),
        "CREATE SCHEMA billing;\nCREATE TYPE billing.\"invoice.state\" AS ENUM ('open');\n".to_owned(),
    )])
    .unwrap();
    let entities = entities(&extraction);
    let item = entities.values().find(|entity| entity["kind"] == "enum").unwrap();
    assert_eq!(item["data"]["namespace"], json!("billing"));
}

#[test]
fn a_json_default_is_read_as_json_to_the_depth_serde_json_reads_and_kept_as_its_literal_past_it() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let extraction = from_sql(&format!(
        "CREATE TABLE public.plots (\n    a jsonb DEFAULT '{}'::jsonb,\n    b jsonb DEFAULT '{}'::jsonb\n);\n",
        nested(127),
        nested(128)
    ));
    let entities = entities(&extraction);
    // The program's extraction nests the deepest default inside its own objects and arrays, and is still read whole.
    let mut deepest = &entities["column:table%3A%2Fplots/a"]["data"]["default"];
    for _ in 0..126 {
        deepest = &deepest[0];
    }
    assert_eq!(deepest, &json!([]));
    assert_eq!(entities["column:table%3A%2Fplots/b"]["data"]["default"], json!(nested(128)));
}
