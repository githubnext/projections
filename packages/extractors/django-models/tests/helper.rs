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
