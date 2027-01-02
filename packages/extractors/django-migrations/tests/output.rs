//! django-migrations' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_django_migrations::{ID, collect};
use projections_extractor_sdk::{Context, repository_files, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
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
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let root = root.canonicalize().unwrap();
    let files = repository_files(&root).unwrap();
    let definition = json!({"id": "database", "extractor": ID, "inputs": inputs});
    // Only the search path, on which the built-in finds the machine's Python to run its program.
    let path = std::env::var("PATH").unwrap_or_default();
    let cx = Context::new(ID, testing::request(&root, definition, false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_files(files);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

const INITIAL: &str = "from django.db import migrations, models\n\nclass Migration(migrations.Migration):\n    initial = True\n    operations = [\n        migrations.CreateModel(name='Region', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),\n        migrations.CreateModel(name='Site', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),\n        migrations.CreateModel(name='Rack', fields=[('id', models.AutoField(primary_key=True)), ('lft', models.IntegerField()), ('rght', models.IntegerField())]),\n    ]\n";

const PATHS: &str = "from django.db import migrations, models\n\nTREE_MODELS = (\n    'region', 'site', 'rack',\n)\nLEGACY_FIELDS = ('lft', 'rght')\n\n\nclass Migration(migrations.Migration):\n    dependencies = [('regions', '0001_initial')]\n    operations = [\n        *[\n            migrations.AddField(model_name=m, name='path', field=models.TextField(default=''))\n            for m in TREE_MODELS\n        ],\n        *[migrations.AddField(model_name=m, name='sort_path', field=models.TextField(default='')) for m in TREE_MODELS if m != 'rack'],\n        migrations.RunPython(migrations.RunPython.noop),\n        *[\n            migrations.RemoveField(model_name=m, name=f)\n            for m in TREE_MODELS for f in LEGACY_FIELDS\n        ],\n    ]\n";

const CONCATENATED: &str = "from django.db import migrations, models\n\nADD_CODES = [\n    migrations.AddField('region', 'code', models.CharField(max_length=8, null=True)),\n]\nADD_NOTES = [migrations.AddField('site', 'notes', models.TextField(blank=True))]\n\n\nclass Migration(migrations.Migration):\n    dependencies = [('regions', '0002_paths')]\n    operations = (\n        ADD_CODES\n        + ADD_NOTES\n    )\n";

/// A migration with operations the fixtures don't have: PostgreSQL's, `SeparateDatabaseAndState`, `RunSQL` with state
/// operations, `RunPython`, ORM-only options, and a project's own operation class.
const OPERATIONS: &str = "from django.contrib.postgres.operations import AddIndexConcurrently, HStoreExtension, CreateExtension
from django.db import migrations, models
from shop.migrations.operations import CreateAuditTrigger


class Migration(migrations.Migration):
    atomic = False
    dependencies = [('ledger', '0001_initial')]
    operations = [
        HStoreExtension(),
        CreateExtension('pg_trgm'),
        AddIndexConcurrently('entry', models.Index(fields=['memo'], name='entry_memo_idx')),
        migrations.SeparateDatabaseAndState(
            database_operations=[migrations.RunSQL('ALTER TABLE ledger_entry ADD COLUMN posted boolean')],
            state_operations=[migrations.AddField('entry', 'posted', models.BooleanField(default=False))],
        ),
        migrations.RunSQL(
            'CREATE TABLE ledger_archive (id bigint)',
            state_operations=[migrations.CreateModel(name='Archive', fields=[('id', models.BigIntegerField(primary_key=True))], options={'db_table': 'ledger_archive'})],
        ),
        migrations.RunPython(migrations.RunPython.noop),
        migrations.AlterModelManagers(name='entry', managers=[]),
        CreateAuditTrigger('entry'),
        migrations.AlterModelTable(name='entry', table='ledger_entries'),
        migrations.RenameField('entry', 'memo', 'note'),
        migrations.AddConstraint('entry', models.CheckConstraint(condition=models.Q(amount__gte=0), name='entry_amount_positive')),
    ]
";

const LEDGER: &str = "from django.db import migrations, models


class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(
            name='Entry',
            fields=[
                ('id', models.BigAutoField(primary_key=True)),
                ('memo', models.CharField(max_length=200)),
                ('amount', models.DecimalField(max_digits=12, decimal_places=2)),
                ('attributes', models.JSONField(default=dict)),
            ],
        ),
    ]
";

#[test]
fn django_migrations_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let bookshop = scratch.path().join("bookshop");
    copy(&fixtures().join("bookshop"), &bookshop);
    check("bookshop", &bookshop, json!({}));
    for backend in ["mysql", "sqlite"] {
        check(&format!("bookshop-{backend}"), &bookshop, json!({"backend": backend}));
    }
    check(
        "bookshop-fields",
        &bookshop,
        json!({"backend": "sqlite", "fields": {"bookshop.fields.MoneyField": "DecimalField"}}),
    );
    check("bookshop-catalog", &bookshop, json!({"apps": ["bookshop/catalog"]}));
    check("bookshop-everything", &bookshop, json!({"exclude": []}));
    check("bookshop-user", &bookshop, json!({"userModel": "accounts.Customer"}));
    for (name, inputs) in [
        ("invalid-backend", json!({"backend": "oracle"})),
        ("invalid-user", json!({"userModel": "User"})),
        ("invalid-fields", json!({"fields": {"x.Y": "Money"}})),
        ("invalid-apps", json!({"apps": 3})),
    ] {
        check(name, &bookshop, inputs);
    }

    let regions = scratch.path().join("regions");
    write(&regions, "regions/migrations/__init__.py", "");
    write(&regions, "regions/migrations/0001_initial.py", INITIAL);
    write(&regions, "regions/migrations/0002_paths.py", PATHS);
    write(&regions, "regions/migrations/0003_concatenated.py", CONCATENATED);
    check("regions", &regions, json!({}));

    let ledger = scratch.path().join("ledger");
    write(&ledger, "ledger/migrations/__init__.py", "");
    write(&ledger, "ledger/migrations/0001_initial.py", LEDGER);
    write(&ledger, "ledger/migrations/0002_operations.py", OPERATIONS);
    check("operations", &ledger, json!({}));
    check("operations-mysql", &ledger, json!({"backend": "mysql"}));

    let empty = scratch.path().join("empty");
    write(&empty, "README.md", "No Django yet\n");
    check("absent", &empty, json!({}));
    check(
        "absent-selected",
        &empty,
        json!({"apps": ["shop/**"], "exclude": "legacy/*", "backend": "mysql", "userModel": "accounts.User", "swappable": {"PAGES_PAGE_MODEL": "cms.Page"}}),
    );

    // Each fixture project with the inputs it's read with: many operations, fields and forms of Python at once
    // (`kitchen`), and one behavior each.
    for (name, fixture, inputs) in [
        ("kitchen", "kitchen", json!({})),
        (
            "kitchen-mysql",
            "kitchen",
            json!({"backend": "mysql", "userModel": "people.Person"}),
        ),
        (
            "kitchen-sqlite",
            "kitchen",
            json!({"backend": "sqlite", "swappable": {"PEOPLE_LEAD_MODEL": "people.Person"}, "fields": {"store.fields.MoneyField": "DecimalField"}}),
        ),
        ("kitchen-everything", "kitchen", json!({"exclude": "nothing/**"})),
        ("twins", "twins", json!({})),
        ("labels", "labels", json!({})),
        ("labels-broken", "labels", json!({"apps": "blog/*"})),
        ("generated", "generated", json!({})),
        ("swapper", "swapper", json!({})),
        ("swapper-swapped", "swapper", json!({"swappable": {"PAGES_PAGE_MODEL": "cms.Page"}})),
        ("helpers", "helpers", json!({})),
        ("helpers-unread", "helpers-unread", json!({})),
        ("cycle", "cycle", json!({})),
        // Only a package's initializer and modules Django skips, a test app, and modules outside a package: no app read.
        ("absent-initializers", "initializers", json!({})),
        ("initializers-everything", "initializers", json!({"exclude": []})),
    ] {
        let root = scratch.path().join(fixture);
        if !root.exists() {
            copy(&fixtures().join(fixture), &root);
        }
        check(name, &root, inputs);
    }
}

/// A revision without a migration of the apps read has no tables, which the built-in says without Python.
#[test]
fn an_absent_revision_needs_no_python() {
    for (fixture, inputs) in [
        ("initializers", json!({})),
        ("bookshop", json!({"apps": "nothing/*", "backend": "sqlite"})),
    ] {
        let root = fixtures().join(fixture).canonicalize().unwrap();
        let definition = json!({"id": "database", "extractor": ID, "inputs": inputs});
        let cx = Context::new(ID, testing::request(&root, definition, false))
            .unwrap()
            .with_environment(BTreeMap::from([("PATH".to_owned(), String::new())]))
            .with_files(repository_files(&root).unwrap());
        let extraction = testing::extract(&cx, collect).unwrap_or_else(|error| panic!("{fixture}: {error:#}"));
        assert_eq!(extraction["presence"], "absent", "{fixture}");
    }
}

/// An app glob the definition declares with a `\` is refused, on every system, rather than selecting no app.
#[test]
fn an_app_glob_with_a_backslash_is_refused() {
    let root = fixtures().join("bookshop").canonicalize().unwrap();
    // With `inputs.fields` too, which the program alone reads: the globs are checked before it runs.
    for inputs in [
        json!({"apps": "shop\\*"}),
        json!({"exclude": ["shop\\*"]}),
        json!({"fields": {}, "apps": "shop\\*"}),
        json!({"fields": {}, "exclude": ["shop\\*"]}),
    ] {
        let definition = json!({"id": "database", "extractor": ID, "inputs": inputs});
        let cx = Context::new(ID, testing::request(&root, definition, false))
            .unwrap()
            .with_environment(BTreeMap::from([("PATH".to_owned(), String::new())]))
            .with_files(repository_files(&root).unwrap());
        let failure = testing::extract(&cx, collect).unwrap_err();
        assert!(
            format!("{failure:#}").contains("Use / to separate the folders of a declared path, not \\: shop\\*"),
            "{inputs}: {failure:#}"
        );
    }
}
