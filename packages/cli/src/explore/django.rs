//! `django-schema` and `django-migrations` proposals need Django: a
//! `models.py` or `migrations/` package alone is any Python package's module of
//! that name. The project must have a `manage.py` or a Python dependency
//! manifest that names Django. Where the project has migrations, explore
//! proposes `django-migrations`, which reads them without Python, and
//! `django-schema`, which runs the project, only when asked
//! ([`prefer_migrations`]), unless its only migrations are test apps'. A `django-migrations` proposal's
//! `inputs.userModel` is the `AUTH_USER_MODEL` the project's settings set,
//! when they set one; a `django-schema` proposal's settings, import root and
//! environment are [`settings`]' and [`environment`]'s.

mod environment;
mod settings;
#[cfg(test)]
mod tests;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use super::Listing;
use super::policies::{Match, Policy, Scan, configuration};
use super::steps::Toolchain;

const EXTRACTOR: &str = "django-schema";
const MIGRATIONS: &str = "django-migrations";

/// Each proposed only for a project that uses Django, with the settings it can name.
pub(super) const POLICIES: &[Policy] = &[
    Policy::template(MIGRATIONS).applies(uses).prepare(prepared),
    Policy::template(EXTRACTOR)
        .applies(uses)
        .prepare(prepared)
        .toolchain(Toolchain::Python),
];

fn uses(scan: &Scan, _: &[Match]) -> bool {
    !excluded(scan.id, scan.root, scan.listing.files)
}

fn prepared(definition: &mut Value, scan: &Scan, _: &[Match], _: Option<&Value>) -> Option<Vec<Value>> {
    configuration(prepare(definition, scan.id, scan.root, scan.listing))
}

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

/// Prepares a proposal for the project in the repository at `root`, whose files `listing` lists: a `django-schema`
/// one's settings module, import root, Python and the prepare step its environment needs, or a `django-migrations`
/// one's `inputs.userModel`. Returns what else it needs; nothing for any other extractor.
pub(super) fn prepare(definition: &mut Value, extractor: &str, root: &Path, listing: &Listing) -> Vec<Value> {
    let files = listing.files;
    match extractor {
        MIGRATIONS => user_model(definition, root, files),
        EXTRACTOR => {
            let mut needs = settings::prepare(definition, root, files, listing.subjects, listing.every);
            needs.extend(environment::prepare(definition, root, files));
            needs
        }
        _ => Vec::new(),
    }
}

/// A `django-schema` candidate prepared as explore prepares one it proposes, when `requested` names it but explore
/// found no models to propose it for (a project of Django's own apps only, say): its needs then say what it lacks,
/// rather than adopt writing the template's placeholder settings.
pub(super) fn named(candidates: &mut Vec<Value>, requested: &[String], root: &Path, listing: &Listing) {
    if !requested.iter().any(|id| id == EXTRACTOR) || candidates.iter().any(|candidate| candidate["id"] == EXTRACTOR) {
        return;
    }
    let catalog = crate::extractors::catalog();
    let Some(descriptor) = catalog["extractors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|descriptor| descriptor["id"] == EXTRACTOR)
    else {
        return;
    };
    let mut definition = descriptor["template"].clone();
    let needs = prepare(&mut definition, EXTRACTOR, root, listing);
    let basis = json!({"named": true, "count": 0, "examples": []});
    let mut candidate = super::candidate(descriptor, EXTRACTOR, basis, None, definition);
    if !needs.is_empty() {
        candidate["needs"] = json!(needs);
    }
    candidates.push(candidate);
}

/// Keeps one Django schema proposal per project: `django-migrations`, which reads the committed migrations, where the
/// project has them; `django-schema`, which runs the project, only where it has none, where `requested` names it, or
/// where a definition already adopts it. Migrations count only in apps `django-migrations` reads by default among
/// `subjects`: those of test, fixture, example and vendored apps alone leave `django-schema` proposed.
pub(super) fn prefer_migrations(candidates: &mut Vec<Value>, requested: &[String], subjects: &[String]) {
    if requested.iter().any(|id| id == EXTRACTOR)
        || !candidates.iter().any(|candidate| candidate["extractor"] == MIGRATIONS)
        || projections_extractor_catalog::django_app_labels(subjects, |_| None).is_empty()
    {
        return;
    }
    candidates.retain(|candidate| candidate["extractor"] != EXTRACTOR || candidate["adopted"].is_string());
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
