//! The files stage works as its inputs do: it rejects what the definition's inputs reject, before it reads anything,
//! and reads the application, migrations and dump it's given as the definition's are read.

use projections_extractor_laravel_database::{Options, Pipeline, defaults, extract, files, options};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const USERS: &str = "<?php\n\nuse Illuminate\\Database\\Migrations\\Migration;\nuse Illuminate\\Database\\Schema\\Blueprint;\nuse Illuminate\\Support\\Facades\\Schema;\n\nreturn new class extends Migration {\n    public function up(): void\n    {\n        Schema::create('users', function (Blueprint $table) {\n            $table->id();\n            $table->string('email')->unique();\n        });\n    }\n};\n";

const DUMP: &str = "CREATE TABLE `teams` (\n  `id` bigint unsigned NOT NULL AUTO_INCREMENT,\n  PRIMARY KEY (`id`)\n);\n";

/// An application in `site/`, with a migration of its own, one in `modules/billing` and a schema dump.
fn site() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("site/composer.json", r#"{"require": {"laravel/framework": "^11.0"}}"#);
    write("site/database/migrations/2024_01_01_000000_create_users_table.php", USERS);
    write(
        "site/modules/billing/2024_02_01_000000_create_invoices_table.php",
        &USERS.replace("'users'", "'invoices'"),
    );
    write("site/database/schema/mysql-schema.sql", DUMP);
    root
}

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "schema", "extractor": "laravel-schema", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

fn by_hand(application: Option<&str>, paths: &[&str], dump: Option<&str>) -> Pipeline {
    let paths = paths.iter().map(|path| (*path).to_owned()).collect();
    defaults(&Options::default()).replace(
        "laravel-schema/files",
        files(application.map(str::to_owned), paths, dump.map(str::to_owned)),
    )
}

#[test]
fn the_files_stage_rejects_what_the_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    for (application, paths, dump, inputs) in [
        (Some(""), &[][..], None, json!({"application": ""})),
        (Some(" "), &[], None, json!({"application": " "})),
        (None, &[""], None, json!({"paths": ""})),
        (None, &["modules", " "], None, json!({"paths": ["modules", " "]})),
        (None, &[], Some(""), json!({"dump": ""})),
        (None, &[""], Some(""), json!({"paths": [""], "dump": ""})),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        // A revision without an application is checked too.
        let failure = run(empty.path(), json!({}), |_| by_hand(application, paths, dump)).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), input, "{inputs}");
    }
}

#[test]
fn the_files_stage_reads_what_it_is_given_as_the_inputs_are_read() {
    let root = site();
    for inputs in [
        json!({"application": "./site/", "paths": "site/modules/billing/"}),
        json!({"application": "site", "dump": "site/database/schema/mysql-schema.sql"}),
        json!({"application": "site", "dump": "./missing.sql"}),
        json!({"paths": ["site/modules/billing"]}),
        json!({}),
    ] {
        let declared = run(root.path(), inputs.clone(), defaults).unwrap();
        let given = options(&json!({"inputs": inputs})).unwrap();
        let paths: Vec<&str> = given.paths.iter().map(String::as_str).collect();
        let made = run(root.path(), json!({}), |_| {
            by_hand(given.application.as_deref(), &paths, given.dump.as_deref())
        })
        .unwrap();
        assert_eq!(made, declared, "{inputs}");
    }
}
