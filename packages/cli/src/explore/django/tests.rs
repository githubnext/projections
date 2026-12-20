use super::environment::interpreter;
use super::{Listing, excluded, named, prefer_migrations, uses_django};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Prepares `definition` for `extractor` with `files` (also its subjects) and `every`.
fn prepare(definition: &mut Value, extractor: &str, root: &Path, files: &[String], every: &[String]) -> Vec<Value> {
    super::prepare(
        definition,
        extractor,
        root,
        &Listing {
            files,
            subjects: files,
            every,
        },
    )
}

fn files(names: &[&str]) -> Vec<String> {
    let mut files: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    files.sort();
    files
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn schema() -> Value {
    json!({"id": "django-schema", "extractor": "django-schema", "inputs": {"settings": "app.settings"}})
}

/// The proposal's inputs and the messages of its needs other than the environment's.
fn settings(root: &Path, files: &[String], every: &[String]) -> (Value, Vec<String>) {
    let mut definition = schema();
    let needs = prepare(&mut definition, "django-schema", root, files, every);
    let mut inputs = definition["inputs"].clone();
    inputs.as_object_mut().unwrap().remove("python");
    let messages = needs
        .iter()
        .filter(|need| need["kind"] != "environment")
        .map(|need| {
            assert_eq!(need["blocking"], true, "{need}");
            need["message"].as_str().unwrap().to_owned()
        })
        .collect();
    (inputs, messages)
}

#[test]
fn settings_are_the_module_the_project_names_from_the_directory_that_holds_it() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    write(
        root,
        "manage.py",
        "def main():\n    os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'shop.settings.dev')\n",
    );
    let project = files(&["manage.py", "shop/settings/dev.py", "shop/orders/models.py"]);
    assert_eq!(
        settings(root, &project, &project),
        (json!({"settings": "shop.settings.dev"}), vec![])
    );

    // A project in a subdirectory is imported from there.
    write(
        root,
        "site/manage.py",
        "os.environ.setdefault(\"DJANGO_SETTINGS_MODULE\", \"site.settings\")\n",
    );
    write(
        root,
        "site/site/wsgi.py",
        "os.environ.setdefault(\"DJANGO_SETTINGS_MODULE\", \"site.settings\")\n",
    );
    let nested = files(&[
        "site/manage.py",
        "site/site/settings.py",
        "site/site/wsgi.py",
        "site/dcim/models.py",
    ]);
    assert_eq!(
        settings(root, &nested, &nested),
        (json!({"settings": "site.settings", "root": "site"}), vec![])
    );

    // A module no directory above its naming file holds, or none named, needs setting; the placeholder never stays.
    let (inputs, needs) = settings(root, &files(&["manage.py", "src/web/dev.py"]), &[]);
    assert_eq!(inputs, json!({}));
    assert!(
        needs[0].contains("(shop.settings.dev) isn't under the directory of the file that names it"),
        "{needs:?}"
    );
    let (_, needs) = settings(root, &files(&["requirements.txt", "app/models.py"]), &[]);
    assert!(
        needs[0].starts_with("no manage.py, wsgi.py or asgi.py names a settings module"),
        "{needs:?}"
    );

    // Several: it says which.
    write(root, "asgi.py", "os.environ[\"DJANGO_SETTINGS_MODULE\"] = \"shop.settings.prod\"\n");
    let several = files(&["asgi.py", "manage.py", "shop/settings/dev.py", "shop/settings/prod.py"]);
    let (_, needs) = settings(root, &several, &several);
    assert!(needs[0].contains("(shop.settings.dev, shop.settings.prod)"), "{needs:?}");
    assert!(prepare(&mut schema(), "prisma-schema", root, &several, &several).is_empty());
}

#[test]
fn a_library_reads_its_test_settings_and_keeps_the_apps_it_ships() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    write(
        root,
        "mylib/test/manage.py",
        "os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'mylib.test.settings')\n",
    );
    write(
        root,
        "mylib/images/apps.py",
        "class ImagesConfig(AppConfig):\n    label = 'mylibimages'\n",
    );
    let shipped = files(&[
        "mylib/migrations/__init__.py",
        "mylib/migrations/0001_initial.py",
        "mylib/images/apps.py",
        "mylib/images/migrations/__init__.py",
        "mylib/images/migrations/0001_initial.py",
    ]);
    let mut every = shipped.clone();
    every.extend(files(&[
        "mylib/test/manage.py",
        "mylib/test/settings.py",
        "mylib/test/testapp/migrations/__init__.py",
        "mylib/test/testapp/migrations/0001_initial.py",
    ]));
    every.sort();
    assert_eq!(
        settings(root, &shipped, &every),
        (json!({"settings": "mylib.test.settings", "apps": ["mylib", "mylibimages"]}), vec![])
    );
}

#[test]
fn a_library_s_test_settings_are_its_tests_and_its_apps_include_generated_migrations() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    write(
        root,
        "mylib/tests/manage.py",
        "os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'mylib.tests.settings')\n",
    );
    write(
        root,
        "examples/demo/manage.py",
        "os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'demo.settings')\n",
    );
    write(
        root,
        "mylib/tests/examples/manage.py",
        "os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'other.settings')\n",
    );
    let every = files(&[
        "examples/demo/manage.py",
        "examples/demo/demo/settings.py",
        "mylib/migrations/0001_initial.py",
        "mylib/migrations/__init__.py",
        "mylib/tests/examples/manage.py",
        "mylib/tests/manage.py",
        "mylib/tests/settings.py",
        "other/settings.py",
    ]);
    // Its migrations are marked generated, so only its subjects list them.
    let subjects = files(&["mylib/migrations/0001_initial.py", "mylib/migrations/__init__.py"]);
    let mut definition = schema();
    let listing = Listing {
        files: &[],
        subjects: &subjects,
        every: &every,
    };
    let needs = super::prepare(&mut definition, "django-schema", root, &listing);
    assert!(needs.iter().all(|need| need["kind"] == "environment"), "{needs:?}");
    assert_eq!(definition["inputs"]["settings"], "mylib.tests.settings");
    assert_eq!(definition["inputs"]["apps"], json!(["mylib"]));
}

#[test]
fn a_library_testing_directory_is_its_tests() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    write(
        root,
        "mylib/testing/manage.py",
        "os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'mylib.testing.settings')\n",
    );
    // Explore's listing keeps `testing`, so the project's files hold it too.
    let listed = files(&[
        "mylib/migrations/0001_initial.py",
        "mylib/migrations/__init__.py",
        "mylib/testing/manage.py",
        "mylib/testing/settings.py",
    ]);
    let (inputs, needs) = settings(root, &listed, &listed);
    assert_eq!(
        (inputs, needs),
        (json!({"settings": "mylib.testing.settings", "apps": ["mylib"]}), vec![])
    );
}

#[test]
fn the_environment_needs_a_prepare_step_that_installs_the_project_s_python_packages() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let mut definition = schema();
    let needs = prepare(&mut definition, "django-schema", root, &files(&["uv.lock", "pyproject.toml"]), &[]);
    let environment = needs.iter().find(|need| need["kind"] == "environment").unwrap();
    assert_eq!(environment["blocking"], true);
    let step = json!({"id": "python", "run": ["uv", "sync", "--frozen"], "key": ["uv.lock", "pyproject.toml"]});
    assert_eq!(environment["prepare"], step);
    assert_eq!(environment["steps"], json!([step]));
    assert_eq!(definition["inputs"]["python"], interpreter(".venv"));
    let needs = prepare(
        &mut schema(),
        "django-schema",
        root,
        &files(&["requirements/base.txt", "requirements/dev.txt"]),
        &[],
    );
    let environment = needs.iter().find(|need| need["kind"] == "environment").unwrap();
    let (python, venv) = if cfg!(windows) {
        ("python", ".venv\\Scripts\\python.exe")
    } else {
        ("python3", ".venv/bin/python")
    };
    let key = json!(["requirements*.txt", "requirements/**", "constraints*.txt"]);
    assert_eq!(
        environment["steps"],
        json!([
            {"id": "venv", "run": [python, "-m", "venv", ".venv"], "key": key},
            {"id": "python", "run": [venv, "-m", "pip", "install", "-r", "requirements/base.txt"], "key": key}
        ])
    );
    // Two steps, so there's no one `prepare` step.
    assert!(environment["prepare"].is_null(), "{environment}");
    // Once the environment file installs them, nothing is needed.
    write(
        root,
        ".github/projections/environment.json",
        r#"{"format": "projections.environment", "version": 0, "prepare": [{"id": "deps", "run": ["uv", "sync"], "key": ["uv.lock"]}]}"#,
    );
    let mut definition = schema();
    let needs = prepare(&mut definition, "django-schema", root, &files(&["uv.lock"]), &[]);
    assert!(needs.iter().all(|need| need["kind"] != "environment"), "{needs:?}");
    assert_eq!(definition["inputs"]["python"], interpreter(".venv"));
}

#[test]
fn migrations_are_preferred_and_the_registry_is_offered_when_asked() {
    let candidate = |extractor: &str, adopted: Value| json!({"id": extractor, "extractor": extractor, "adopted": adopted});
    let proposed = || vec![candidate("django-migrations", Value::Null), candidate("django-schema", Value::Null)];
    let ids = |candidates: &[Value]| candidates.iter().map(|c| c["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let apps = files(&["shop/migrations/__init__.py", "shop/migrations/0001_initial.py"]);
    let mut found = proposed();
    prefer_migrations(&mut found, &[], &apps);
    assert_eq!(ids(&found), ["django-migrations"]);
    let mut found = proposed();
    prefer_migrations(&mut found, &["django-schema".to_owned()], &apps);
    assert_eq!(ids(&found), ["django-migrations", "django-schema"]);
    // Without migrations, or once adopted, it stays.
    let mut found = vec![candidate("django-schema", Value::Null)];
    prefer_migrations(&mut found, &[], &apps);
    assert_eq!(ids(&found), ["django-schema"]);
    let mut found = vec![
        candidate("django-migrations", Value::Null),
        candidate("django-schema", json!("database")),
    ];
    prefer_migrations(&mut found, &[], &apps);
    assert_eq!(ids(&found), ["django-migrations", "django-schema"]);
    // Migrations only in a test app, which django-migrations leaves out, don't stand in for the models.
    let tests = files(&[
        "app/testing/testapp/migrations/__init__.py",
        "app/testing/testapp/migrations/0001_initial.py",
    ]);
    let mut found = proposed();
    prefer_migrations(&mut found, &[], &tests);
    assert_eq!(ids(&found), ["django-migrations", "django-schema"]);
}

#[test]
fn django_needs_a_manage_py_or_a_manifest_that_names_it() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("pyproject.toml"), "[project]\ndependencies = [\"typer\"]\n").unwrap();
    assert!(!uses_django(root.path(), &files(&["pyproject.toml", "src/app/models.py"])));
    assert!(excluded(
        "django-schema",
        root.path(),
        &files(&["pyproject.toml", "src/app/models.py"])
    ));
    assert!(!excluded("prisma-schema", root.path(), &files(&["pyproject.toml"])));
    assert!(uses_django(root.path(), &files(&["src/manage.py", "src/app/models.py"])));
    fs::create_dir(root.path().join("requirements")).unwrap();
    fs::write(root.path().join("requirements/base.txt"), "Django>=5.0\n").unwrap();
    assert!(uses_django(root.path(), &files(&["requirements/base.txt", "app/models.py"])));
    fs::write(
        root.path().join("pyproject.toml"),
        "dependencies = [\"django-environ\", \"Django~=5.1\"]\n",
    )
    .unwrap();
    assert!(uses_django(root.path(), &files(&["pyproject.toml"])));
}

#[test]
fn migrations_read_the_user_model_the_settings_set() {
    let root = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| write(root.path(), path, text);
    let template = || json!({"id": "django-migrations", "extractor": "django-migrations"});
    write("shop/settings/base.py", "AUTH_USER_MODEL = \"accounts.Customer\"\n");
    write("shop/settings/test.py", "from .base import *\nAUTH_USER_MODEL = 'auth.User'\n");
    let mut definition = template();
    let project = files(&[
        "shop/settings/base.py",
        "shop/settings/test.py",
        "shop/accounts/migrations/0001_initial.py",
    ]);
    assert!(prepare(&mut definition, "django-migrations", root.path(), &project, &project).is_empty());
    assert_eq!(definition["inputs"], json!({"userModel": "accounts.Customer"}));
    // Django's own model needs nothing; several need choosing.
    let mut definition = template();
    assert!(
        prepare(
            &mut definition,
            "django-migrations",
            root.path(),
            &files(&["shop/settings/test.py"]),
            &[]
        )
        .is_empty()
    );
    assert!(definition.get("inputs").is_none());
    write("shop/other_settings.py", "AUTH_USER_MODEL = 'staff.Member'\n");
    let needs = prepare(
        &mut template(),
        "django-migrations",
        root.path(),
        &files(&["shop/settings/base.py", "shop/other_settings.py"]),
        &[],
    );
    assert!(
        needs[0]["message"].as_str().unwrap().contains("(accounts.Customer, staff.Member)"),
        "{needs:?}"
    );
    assert!(excluded(
        "django-migrations",
        root.path(),
        &files(&["pyproject.toml", "app/migrations/0001_initial.py"])
    ));
}

#[test]
fn a_registry_asked_for_where_explore_found_no_models_says_what_it_needs() {
    let root = tempfile::tempdir().unwrap();
    let listed = files(&["manage.py", "pyproject.toml"]);
    let listing = Listing {
        files: &listed,
        subjects: &listed,
        every: &listed,
    };
    let mut found = vec![];
    named(&mut found, &[], root.path(), &listing);
    assert!(found.is_empty());
    named(&mut found, &["django-schema".to_owned()], root.path(), &listing);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["basis"]["named"], true);
    // No placeholder settings, and needs that keep adopt from writing it.
    assert!(found[0]["definition"]["inputs"].get("settings").is_none());
    assert!(found[0]["needs"].as_array().unwrap().iter().any(|need| need["blocking"] == true));
    named(&mut found, &["django-schema".to_owned()], root.path(), &listing);
    assert_eq!(found.len(), 1);
}
