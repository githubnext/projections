use std::path::Path;
use std::process::Command;

#[test]
fn helper_is_valid_python_without_importing_django_or_running_target_code() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("helper");
    let output = Command::new("python3")
        .args([
            "-c",
            "import sys; from pathlib import Path\n\
             for p in sorted(Path(sys.argv[1]).glob('*.py')): compile(p.read_text(), str(p), 'exec')",
        ])
        .arg(&helper)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .output()
        .expect("Python 3 is required to check the Django helper");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn callable_defaults_are_named_by_their_qualified_name_without_being_called() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("helper");
    let output = Command::new("python3")
        .args([
            "-c",
            "import datetime, sys, uuid\n\
             sys.path.insert(0, sys.argv[1])\n\
             from projections_django_values import serialize\n\
             assert serialize(datetime.date.today) == {'callable': 'datetime.date.today'}, serialize(datetime.date.today)\n\
             assert serialize(datetime.datetime.now) == {'callable': 'datetime.datetime.now'}\n\
             assert serialize(uuid.uuid4) == {'callable': 'uuid.uuid4'}\n\
             class Next:\n    def __call__(self):\n        raise AssertionError('never called')\n\
             assert serialize(Next()) == {'callableInstance': '__main__.Next'}, serialize(Next())\n\
             assert serialize(lambda: None) == {'callable': '__main__.<lambda>'}, serialize(lambda: None)",
        ])
        .arg(&helper)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("Python 3 is required to check the Django helper");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn class_attributes_are_named_by_their_nearest_declaration_without_their_values() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("helper");
    let output = Command::new("python3")
        .args([
            "-c",
            "import sys\n\
             sys.path.insert(0, sys.argv[1])\n\
             from projections_django_facts import attributes\n\
             class Base:\n    retention_days = 30\n    cache = []\n    label = 'kept'\n\
             Base.cache.append(Base.cache)\n\
             class Child(Base):\n    @property\n    def retention_days(self):\n        return 1\n\
             assert attributes(Child) == ['cache', 'label'], attributes(Child)",
        ])
        .arg(&helper)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("Python 3 is required to check the Django helper");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_failure_the_helper_reports_is_summarized_in_its_words() {
    use projections_extractor_django_models::{Options, read};
    use projections_extractor_sdk::{Failed, Summaries, spawn_bounded, testing};
    use serde_json::json;

    // The project's root is imported first, so its `django` stands in for one that isn't installed.
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("django")).unwrap();
    std::fs::write(
        root.path().join("django/__init__.py"),
        "raise ImportError(\"No module named 'django'\")\n",
    )
    .unwrap();
    std::fs::write(root.path().join("settings.py"), "").unwrap();
    let definition = json!({"id": "schema", "extractor": "django-schema", "inputs": {"settings": "settings"}});
    let cx = testing::trusted(root.path(), definition)
        .with_files(vec!["django/__init__.py".to_owned(), "settings.py".to_owned()])
        .with_environment(testing::tool_environment())
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
    let options = Options {
        settings: Some("settings".into()),
        ..Options::default()
    };
    let error = read(&cx, &options).err().expect("the helper fails");
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "Loading the project's Django models failed: Django isn't installed in the Python that loads the models: set \
         inputs.python to the one with the project's dependencies, such as ./.venv/bin/python",
        "{error:#}"
    );
    assert_eq!(failed.first.map(|first| first.message).as_deref(), Some("No module named 'django'"));
}
