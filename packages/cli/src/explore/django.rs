//! `django-schema` and `django-migrations` proposals need Django: a
//! `models.py` or `migrations/` package alone is any Python package's module of
//! that name. The project must have a `manage.py` or a Python dependency
//! manifest that names Django. A `django-schema` proposal's settings module is
//! the one the project's `manage.py`, `wsgi.py` or `asgi.py` names, when the
//! extractor can import it from the project's root; otherwise the proposal
//! needs `inputs.settings` set, never the template's placeholder. A
//! `django-migrations` proposal's `inputs.userModel` is the
//! `AUTH_USER_MODEL` the project's settings set, when they set one.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

const EXTRACTOR: &str = "django-schema";
const MIGRATIONS: &str = "django-migrations";

/// Manifest bytes read at most, for the word `django`.
const MAX_MANIFEST: u64 = 1024 * 1024;

/// Whether `extractor` is `django-schema` or `django-migrations` and the project doesn't use Django.
pub(super) fn excluded(extractor: &str, root: &Path, files: &[String]) -> bool {
    (extractor == EXTRACTOR || extractor == MIGRATIONS) && !uses_django(root, files)
}

/// Whether the project in the repository at `root`, whose files are `files`
/// (relative to it), uses Django.
fn uses_django(root: &Path, files: &[String]) -> bool {
    let project = crate::project::directory(root);
    let word = regex::Regex::new(r"(?i)\bdjango\b").expect("valid pattern");
    files.iter().any(|file| {
        let name = file.rsplit('/').next().unwrap_or(file);
        if name == "manage.py" {
            return true;
        }
        manifest(file, name) && read(&project.join(file)).is_some_and(|text| word.is_match(&text))
    })
}

/// Prepares a `django-schema` proposal for the project in the repository at
/// `root`, whose files are `files`: sets `inputs.settings` to the one settings
/// module its entry points name, or returns the configuration it needs; and a
/// `django-migrations` one's `inputs.userModel`. Nothing for any other
/// extractor.
pub(super) fn prepare(definition: &mut Value, extractor: &str, root: &Path, files: &[String]) -> Vec<Value> {
    if extractor == MIGRATIONS {
        return user_model(definition, root, files);
    }
    if extractor != EXTRACTOR {
        return Vec::new();
    }
    if let Some(inputs) = definition["inputs"].as_object_mut() {
        inputs.remove("settings");
    }
    let named = settings(&crate::project::directory(root), files);
    let importable: Vec<&String> = named.iter().filter(|module| importable(module, files)).collect();
    let message = match (importable.as_slice(), named.len()) {
        ([module], _) => {
            definition["inputs"]["settings"] = json!(module);
            return Vec::new();
        }
        ([], 0) => "no manage.py, wsgi.py or asgi.py names a settings module: set inputs.settings to the Django settings module, such as mysite.settings".to_owned(),
        ([], _) => format!(
            "the settings module the project names ({}) can't be imported from its root, where the extractor runs: set inputs.settings to the module's path from the root",
            named.iter().cloned().collect::<Vec<_>>().join(", ")
        ),
        (several, _) => format!(
            "the project names several settings modules ({}): set inputs.settings to the one to read",
            several.iter().map(|module| module.as_str()).collect::<Vec<_>>().join(", ")
        ),
    };
    vec![json!({"kind": "configuration", "message": message})]
}

/// Sets a `django-migrations` proposal's `inputs.userModel` to the
/// `AUTH_USER_MODEL` the project's settings modules set, when they set one
/// other than Django's own, or returns the configuration it needs when they
/// set several.
fn user_model(definition: &mut Value, root: &Path, files: &[String]) -> Vec<Value> {
    static ASSIGNED: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?m)^\s*AUTH_USER_MODEL\s*=\s*['"]([A-Za-z_]\w*\.[A-Za-z_]\w*)['"]"#).expect("valid pattern")
    });
    let project = crate::project::directory(root);
    let models: BTreeSet<String> = files
        .iter()
        .filter(|file| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.ends_with(".py") && (name.contains("settings") || file.contains("/settings/") || file.starts_with("settings/"))
        })
        .filter_map(|file| read(&project.join(file)))
        .flat_map(|text| ASSIGNED.captures_iter(&text).map(|found| found[1].to_owned()).collect::<Vec<_>>())
        .filter(|model| model != "auth.User")
        .collect();
    match models.len() {
        0 => Vec::new(),
        1 => {
            definition["inputs"]["userModel"] = json!(models.first());
            Vec::new()
        }
        _ => vec![json!({"kind": "configuration", "message": format!(
            "the project's settings set AUTH_USER_MODEL to several models ({}): set inputs.userModel to the one its migrations' keys reference",
            models.into_iter().collect::<Vec<_>>().join(", ")
        )})],
    }
}

/// The settings modules the project's `manage.py`, `wsgi.py` and `asgi.py` files name for `DJANGO_SETTINGS_MODULE`.
fn settings(project: &Path, files: &[String]) -> BTreeSet<String> {
    static NAMED: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"DJANGO_SETTINGS_MODULE['"]\s*(?:,|\]\s*=)\s*['"]([A-Za-z_][\w.]*)['"]"#).expect("valid pattern")
    });
    files
        .iter()
        .filter(|file| matches!(file.rsplit('/').next(), Some("manage.py" | "wsgi.py" | "asgi.py")))
        .filter_map(|file| read(&project.join(file)))
        .flat_map(|text| NAMED.captures_iter(&text).map(|found| found[1].to_owned()).collect::<Vec<_>>())
        .collect()
}

/// Whether the module `module` is one of `files`: Python imports it from the project's root.
fn importable(module: &str, files: &[String]) -> bool {
    let path = module.replace('.', "/");
    files
        .iter()
        .any(|file| *file == format!("{path}.py") || *file == format!("{path}/__init__.py"))
}

/// Whether `file` (named `name`) declares Python dependencies.
fn manifest(file: &str, name: &str) -> bool {
    ["pyproject.toml", "setup.py", "setup.cfg", "Pipfile"].contains(&name)
        || (name.starts_with("requirements") && name.ends_with(".txt"))
        || (file.contains("requirements/") && name.ends_with(".txt"))
}

/// The start of a regular file, never following a symbolic link: a FIFO or device in the checkout would block discovery.
fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    if !std::fs::symlink_metadata(path).ok()?.file_type().is_file() {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_MANIFEST).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{excluded, prepare, uses_django};
    use serde_json::json;
    use std::fs;

    #[test]
    fn settings_are_the_module_the_project_names_never_a_placeholder() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let template = || json!({"id": "django-schema", "extractor": "django-schema", "inputs": {"settings": "app.settings"}});
        write(
            "manage.py",
            "def main():\n    os.environ.setdefault('DJANGO_SETTINGS_MODULE', 'shop.settings.dev')\n",
        );
        let mut definition = template();
        let project = files(&["manage.py", "shop/settings/dev.py", "shop/orders/models.py"]);
        assert!(prepare(&mut definition, "django-schema", root.path(), &project).is_empty());
        assert_eq!(definition["inputs"], json!({"settings": "shop.settings.dev"}));

        // A module the extractor can't import from the root, or none named, needs setting; the placeholder never stays.
        let mut definition = template();
        let needs = prepare(
            &mut definition,
            "django-schema",
            root.path(),
            &files(&["manage.py", "src/shop/settings/dev.py"]),
        );
        assert_eq!(definition["inputs"], json!({}));
        assert_eq!(needs[0]["kind"], "configuration");
        assert!(
            needs[0]["message"]
                .as_str()
                .unwrap()
                .contains("(shop.settings.dev) can't be imported"),
            "{needs:?}"
        );
        let needs = prepare(
            &mut template(),
            "django-schema",
            root.path(),
            &files(&["requirements.txt", "app/models.py"]),
        );
        assert!(needs[0]["message"].as_str().unwrap().starts_with("no manage.py"), "{needs:?}");

        // Several the project can import: it says which.
        write("asgi.py", "os.environ[\"DJANGO_SETTINGS_MODULE\"] = \"shop.settings.prod\"\n");
        let several = files(&["asgi.py", "manage.py", "shop/settings/dev.py", "shop/settings/prod.py"]);
        let needs = prepare(&mut template(), "django-schema", root.path(), &several);
        assert!(
            needs[0]["message"]
                .as_str()
                .unwrap()
                .contains("(shop.settings.dev, shop.settings.prod)"),
            "{needs:?}"
        );
        assert!(prepare(&mut template(), "prisma-schema", root.path(), &several).is_empty());
    }

    #[test]
    fn django_needs_a_manage_py_or_a_manifest_that_names_it() {
        let root = tempfile::tempdir().unwrap();
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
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
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let template = || json!({"id": "django-migrations", "extractor": "django-migrations"});
        write("shop/settings/base.py", "AUTH_USER_MODEL = \"accounts.Customer\"\n");
        write("shop/settings/test.py", "from .base import *\nAUTH_USER_MODEL = 'auth.User'\n");
        let mut definition = template();
        let project = files(&[
            "shop/settings/base.py",
            "shop/settings/test.py",
            "shop/accounts/migrations/0001_initial.py",
        ]);
        assert!(prepare(&mut definition, "django-migrations", root.path(), &project).is_empty());
        assert_eq!(definition["inputs"], json!({"userModel": "accounts.Customer"}));
        // Django's own model needs nothing; several need choosing.
        let mut definition = template();
        assert!(
            prepare(
                &mut definition,
                "django-migrations",
                root.path(),
                &files(&["shop/settings/test.py"])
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
}
