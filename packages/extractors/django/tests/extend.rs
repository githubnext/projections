//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a project's own migration operation composed
//! on top of the built-in's default composition, through the public library alone, without changing the built-in. Its
//! stage is the example the README's "Extending" section shows.

use projections_extractor_django::{
    Operation, Operations, Options, Pipeline, STAGE_MIGRATIONS, STAGE_STATE, Stage, defaults, extract, state_stage,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

const INITIAL: &str = "from django.db import migrations, models


class Migration(migrations.Migration):
    initial = True
    operations = [
        migrations.CreateModel(
            name='Entry',
            fields=[
                ('id', models.BigAutoField(primary_key=True)),
                ('memo', models.CharField(max_length=200)),
            ],
        ),
    ]
";

const AUDIT: &str = "from django.db import migrations
from shop.migrations.operations import CreateAuditTrigger


class Migration(migrations.Migration):
    dependencies = [('ledger', '0001_initial')]
    operations = [
        CreateAuditTrigger('entry'),
    ]
";

/// The project's operation: `CreateAuditTrigger('model')` installs a trigger that records who last changed a row, in
/// the `changed_by` column it adds.
fn audit() -> Operations {
    let mut operations = Operations::django();
    operations.define(
        "shop.migrations.operations.CreateAuditTrigger",
        Operation::new(|state, op| {
            let Some(model) = op.call.arg(0, "model_name").and_then(|model| model.as_str()) else {
                return Ok(());
            };
            op.expand(
                state,
                &format!("migrations.AddField({model:?}, 'changed_by', models.TextField(null=True))"),
            )
        }),
    );
    operations
}

/// The operation on top of the built-in: its state stage made with the project's operations.
fn compose(options: &Options) -> Pipeline {
    defaults(options).replace(STAGE_STATE, state_stage(options.swappable.clone(), audit()))
}

/// A stage of the team's own, for compositions.
fn mine() -> Stage {
    Stage::new("mine", |_| Ok(()))
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// The extraction `pipeline` make of the ledger app.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    write(&root, "ledger/migrations/__init__.py", "");
    write(&root, "ledger/migrations/0001_initial.py", INITIAL);
    write(&root, "ledger/migrations/0002_audit.py", AUDIT);
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

/// The entities by ID.
fn entities(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_projects_own_operation_composes_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    // The built-in can't know the operation: it lists it as opaque. The extension replays what it stands for.
    assert_eq!(
        built_in["metadata"]["opaque"],
        json!([{"kind": "operation", "detail": "shop.migrations.operations.CreateAuditTrigger", "source": "ledger/migrations/0002_audit.py", "line": 8}])
    );
    assert_eq!(extended["metadata"]["opaque"], json!([]));
    let (built_in, extended) = (entities(&built_in), entities(&extended));
    let changed_by = extended
        .iter()
        .find(|(id, _)| id.ends_with("/changed_by"))
        .map(|(_, entity)| entity.clone())
        .unwrap_or_else(|| panic!("no changed_by in {:?}", extended.keys()));
    assert_eq!(changed_by["evidence"][0]["location"]["line"], 8, "{changed_by}");
    assert_eq!(changed_by["data"]["nullable"], true, "{changed_by}");

    // Everything else is as the built-in draws it.
    assert_eq!(extended.len(), built_in.len() + 1);
    for (id, entity) in &built_in {
        assert_eq!(&extended[id], entity, "{id}");
    }
}

#[test]
fn an_operation_that_stands_for_unreadable_python_fails_naming_it() {
    let mut broken = Operations::django();
    broken.define(
        "shop.migrations.operations.CreateAuditTrigger",
        Operation::new(|state, op| op.expand(state, "migrations.AddField(")),
    );
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    write(&root, "ledger/migrations/__init__.py", "");
    write(&root, "ledger/migrations/0001_initial.py", INITIAL);
    write(&root, "ledger/migrations/0002_audit.py", AUDIT);
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    let error = format!(
        "{:#}",
        testing::extract(&cx, |cx| {
            extract(cx, |options| {
                defaults(options).replace(STAGE_STATE, state_stage(options.swappable.clone(), broken))
            })
        })
        .unwrap_err()
    );
    assert!(error.contains("ledger/migrations/0002_audit.py"), "{error}");
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("operations", [mine()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `operations`")
            && error.contains("django-migrations/files, django-migrations/migrations, django-migrations/state, django-migrations/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "django-migrations/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("operations", [mine()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `operations`, which it doesn't have"), "{error}");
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
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

/// A migration's own operation class that shares its name with one of Django's.
const LOCAL: &str = "from django.db import migrations, models


class AddField(migrations.operations.base.Operation):
    def state_forwards(self, app_label, state):
        stage


class Migration(migrations.Migration):
    dependencies = [('ledger', '0001_initial')]
    operations = [
        AddField('entry', 'note', models.TextField()),
    ]
";

#[test]
fn a_migrations_own_class_named_like_djangos_stays_opaque() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    write(&root, "ledger/migrations/__init__.py", "");
    write(&root, "ledger/migrations/0001_initial.py", INITIAL);
    write(&root, "ledger/migrations/0002_local.py", LOCAL);
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, defaults)).unwrap();
    assert_eq!(
        extraction["metadata"]["opaque"],
        json!([{"kind": "operation", "detail": "AddField", "source": "ledger/migrations/0002_local.py", "line": 12}])
    );
    assert!(!entities(&extraction).keys().any(|id| id.ends_with("/note")));
}

/// The reader's parsed migrations are the core's to reuse: a stage after `migrations` that changes them orders them
/// again with the same orderer.
#[test]
fn a_stage_reorders_the_migrations_with_the_public_orderer() {
    let reorder = Stage::new("reorder", |database| {
        let mut read = std::mem::take(&mut database.migrations);
        read.reverse();
        database.migrations = projections_extractor_django::migrations::order(read, &mut database.notes)?;
        Ok(())
    });
    let built_in = extraction(compose);
    let reordered = extraction(|options| compose(options).after(STAGE_MIGRATIONS, [reorder]));
    assert_eq!(reordered, built_in);
}
