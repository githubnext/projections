//! `django-schema` proposals need Django: a `models.py` alone is any Python
//! package's module of that name. The project must have a `manage.py` or a
//! Python dependency manifest that names Django.

use std::path::Path;

const EXTRACTOR: &str = "django-schema";

/// Manifest bytes read at most, for the word `django`.
const MAX_MANIFEST: u64 = 1024 * 1024;

/// Whether `extractor` is `django-schema` and the project doesn't use Django.
pub(super) fn excluded(extractor: &str, root: &Path, files: &[String]) -> bool {
    extractor == EXTRACTOR && !uses_django(root, files)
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

/// Whether `file` (named `name`) declares Python dependencies.
fn manifest(file: &str, name: &str) -> bool {
    ["pyproject.toml", "setup.py", "setup.cfg", "Pipfile"].contains(&name)
        || (name.starts_with("requirements") && name.ends_with(".txt"))
        || (file.contains("requirements/") && name.ends_with(".txt"))
}

fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_MANIFEST).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{excluded, uses_django};
    use std::fs;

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
}
