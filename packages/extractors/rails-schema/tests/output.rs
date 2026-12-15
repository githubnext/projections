//! rails-schema's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_rails_schema::collect;
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any. Returns the extraction.
fn check(name: &str, root: &Path, inputs: Value) -> Option<Value> {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(files);
    let extraction = match testing::extract(&cx, collect) {
        Ok(extraction) => {
            golden(
                &goldens.join(format!("{name}.json")),
                &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
            );
            Some(extraction)
        }
        Err(error) => {
            golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n"));
            None
        }
    };
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
    extraction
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

/// A schema.rb with statements the reader doesn't read: a conditional column, `execute` and a gem's statement.
const SKIPPED: &str = "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"a\" do |t|\n    t.string \"x\"\n    t.string \"y\" if ENV[\"Y\"]\n  end\n  execute \"CREATE FUNCTION f() ...\"\n  create_function :f, sql_definition: <<-SQL\n    SELECT 1\n  SQL\n  create_trigger(\"a_touch\", generated: true).on(\"a\").before(:update) do\n    \"NEW.x := 1;\"\n  end\nend\n";

const MYSQL: &str = "/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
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
";

const QUOTED: &str = r#"-- A `backtick` in a comment isn't mysqldump's.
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
"#;

const OPTIONS: &str = "CREATE TABLE `people` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci COMMENT='Everyone';
CREATE TABLE `logs` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  PRIMARY KEY (`id`)
) ENGINE=MyISAM DEFAULT CHARSET=latin1;
";

#[test]
fn rails_schema_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = |name: &str| {
        let root = scratch.path().join(name);
        fs::create_dir_all(&root).unwrap();
        root
    };
    for name in ["storefront", "legacy", "storefront-sql"] {
        let at = root(name);
        copy(&fixtures().join(name), &at);
        check(name, &at, json!({}));
    }

    for (name, path, source) in [
        ("before", "db/schema.rb", BEFORE),
        ("after", "db/schema.rb", AFTER),
        ("skipped", "db/schema.rb", SKIPPED),
        ("not-a-schema", "db/schema.rb", "puts 1\n"),
        (
            "bad-foreign-key",
            "db/schema.rb",
            "ActiveRecord::Schema.define do\n  add_foreign_key \"a\", \"b\"\nend\n",
        ),
        (
            "unclosed",
            "db/schema.rb",
            "ActiveRecord::Schema.define do\n  create_table \"a\" do |t|\nend\n",
        ),
        ("dump", "db/structure.sql", DUMP),
        ("mysql", "db/structure.sql", MYSQL),
        ("quoted", "db/structure.sql", QUOTED),
        ("options", "db/structure.sql", OPTIONS),
    ] {
        let at = root(name);
        write(&at, path, source);
        check(name, &at, json!({}));
    }

    let snapshot = root("snapshot");
    let after = scratch.path().join("after");
    let extraction = check("after", &after, json!({})).unwrap();
    write(&snapshot, "schema.json", &serde_json::to_string(&extraction).unwrap());
    check("snapshot", &snapshot, json!({"snapshot": "schema.json"}));

    let web = root("databases");
    write(
        &web,
        "web/db/schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"cacti\"\n  create_table \"pots\" do |t|\n    t.bigint \"cactus_id\"\n  end\n  add_foreign_key \"pots\", \"cacti\"\nend\n",
    );
    write(
        &web,
        "web/db/queue_schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"solid_queue_jobs\"\nend\n",
    );
    write(&web, "web/test/dummy/db/schema.rb", "not ruby at all (\n");
    write(
        &web,
        "web/config/initializers/inflections.rb",
        "ActiveSupport::Inflector.inflections(:en) do |inflect|\n  inflect.irregular \"cactus\", \"cacti\"\n  inflect.acronym \"API\"\nend\n",
    );
    check("databases", &web, json!({}));
    check(
        "databases-without-inflections",
        &web,
        json!({"inflections": "web/config/missing.rb"}),
    );
    write(&web, "api/db/schema.rb", "ActiveRecord::Schema.define do\nend\n");
    check("applications", &web, json!({}));
    check("applications-selected", &web, json!({"schema": "api/db/schema.rb"}));
    check(
        "applications-both",
        &web,
        json!({"schemas": ["web/db/schema.rb", "web/db/queue_schema.rb"]}),
    );
    check("applications-none", &web, json!({"schemas": []}));
    check("applications-missing", &web, json!({"schema": "admin/db/schema.rb"}));

    let both = root("formats");
    write(
        &both,
        "db/schema.rb",
        "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"from_ruby\"\nend\n",
    );
    write(&both, "db/structure.sql", "CREATE TABLE public.from_sql (id bigint NOT NULL);\n");
    check("formats", &both, json!({}));
    write(
        &both,
        "config/application.rb",
        "module Shop\n  class Application < Rails::Application\n    config.active_record.schema_format = :sql unless ENV[\"RUBY\"]\n  end\nend\n",
    );
    check("formats-conditional", &both, json!({}));
    write(
        &both,
        "config/application.rb",
        "module Shop\n  class Application < Rails::Application\n    config.active_record.schema_format = :sql # pg_dump\n  end\nend\n",
    );
    check("formats-sql", &both, json!({}));

    let empty = root("empty");
    write(&empty, "README.md", "No application yet\n");
    check("absent", &empty, json!({}));
}
