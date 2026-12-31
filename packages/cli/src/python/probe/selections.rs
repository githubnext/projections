//! The installations a version manager's selector picks (`PYENV_VERSION` picks `$PYENV_ROOT/versions/3.12`), which a
//! version probe receives only when each is outside the repository ([`super::environment`]): an installation outside it
//! may still be a link into it, such as a registered virtual environment linked to the checkout's `.venv`.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use super::folded;

/// What a variable selects, for [`keep_placed`].
enum Selection {
    /// Not a version manager's selector.
    None,
    /// A selector whose installations can't be placed: another tool's version, one picked under a root that isn't
    /// absolute or isn't known, or in a form that names no directory (mise's `ref:3.12`).
    Unplaced,
    /// A selector and the directories of the installations it picks.
    Installations(Vec<PathBuf>),
}

/// Drops from `environment`, what a probe receives so far, each selector whose installations aren't all outside the
/// checkout at `root` and its repository's other places, as named and with links resolved
/// ([`projections_extractor_sdk::programs::beyond`]), and each it can't place. A name is matched as `windows` reads it.
pub(super) fn keep_placed(environment: &mut BTreeMap<String, String>, root: &Path, windows: bool) {
    let value = |name: &str| {
        environment
            .iter()
            .find(|(other, _)| folded(other, windows) == name)
            .map(|(_, value)| value.clone())
    };
    let dropped: Vec<String> = environment
        .keys()
        .filter(|name| match selection(&folded(name, windows), &value, windows) {
            Selection::None => false,
            Selection::Unplaced => true,
            Selection::Installations(directories) => !directories
                .iter()
                .all(|directory| projections_extractor_sdk::programs::beyond(directory, &[root])),
        })
        .cloned()
        .collect();
    for name in dropped {
        environment.remove(&name);
    }
}

/// What `name`, as matched ([`folded`]), selects, with the other variables' values from `value`. Where a root has a
/// default under `HOME` (`~/.pyenv`), it's used on Unix only.
fn selection(name: &str, value: &dyn Fn(&str) -> Option<String>, windows: bool) -> Selection {
    let Some(selected) = value(name) else {
        return Selection::None;
    };
    let under_home = |path: &str| value("HOME").filter(|_| !windows).map(|home| Path::new(&home).join(path));
    let data = |tool: &str| {
        value("XDG_DATA_HOME")
            .filter(|_| !windows)
            .map(|data| Path::new(&data).join(tool))
            .or_else(|| under_home(".local").map(|local| local.join("share").join(tool)))
    };
    let root = |variable: &str, default: Option<PathBuf>| value(variable).map(PathBuf::from).or(default);
    match name {
        "PYENV_VERSION" => installations(
            selected.split(':'),
            root("PYENV_ROOT", under_home(".pyenv")).map(|root| root.join("versions")),
        ),
        "ASDF_PYTHON_VERSION" => installations(
            selected.split_whitespace(),
            root("ASDF_DATA_DIR", under_home(".asdf")).map(python_installs),
        ),
        "MISE_PYTHON_VERSION" => installations(
            selected.split_whitespace(),
            root("MISE_DATA_DIR", data("mise")).map(python_installs),
        ),
        "RTX_PYTHON_VERSION" => installations(selected.split_whitespace(), root("RTX_DATA_DIR", data("rtx")).map(python_installs)),
        "CONDA_DEFAULT_ENV" => conda(&selected, value("CONDA_PREFIX")),
        _ if other_version(name) => Selection::Unplaced,
        _ => Selection::None,
    }
}

/// Where asdf, mise and rtx keep the Pythons they install under `root`, their data directory.
fn python_installs(root: PathBuf) -> PathBuf {
    root.join("installs").join("python")
}

/// Whether `name` selects another tool's version through asdf, mise or rtx (`ASDF_NODEJS_VERSION`), which this doesn't
/// place.
fn other_version(name: &str) -> bool {
    ["ASDF_", "MISE_", "RTX_"].iter().any(|prefix| name.starts_with(prefix)) && name.ends_with("_VERSION")
}

/// The installations `versions` pick in `directory`: the system's (`system`) is none, and `path:` names one by its
/// absolute path.
fn installations<'a>(versions: impl Iterator<Item = &'a str>, directory: Option<PathBuf>) -> Selection {
    let Some(directory) = directory.filter(|directory| directory.is_absolute()) else {
        return Selection::Unplaced;
    };
    let mut picked = Vec::new();
    for version in versions.filter(|version| !version.is_empty() && *version != "system") {
        if let Some(path) = version.strip_prefix("path:") {
            if !Path::new(path).is_absolute() {
                return Selection::Unplaced;
            }
            picked.push(PathBuf::from(path));
        } else if version.contains(':') {
            return Selection::Unplaced;
        } else {
            picked.push(directory.join(version));
        }
    }
    Selection::Installations(picked)
}

/// The conda environment `selected` names, with `prefix`, the active one's directory: `base` and the active one by name
/// are `prefix`, another is in its `envs`, and one named by its absolute path is that.
fn conda(selected: &str, prefix: Option<String>) -> Selection {
    let Some(prefix) = prefix.map(PathBuf::from).filter(|prefix| prefix.is_absolute()) else {
        return Selection::Unplaced;
    };
    let environment = if Path::new(selected).is_absolute() {
        PathBuf::from(selected)
    } else if selected == "base" || prefix.file_name().is_some_and(|name| name == selected) {
        prefix
    } else {
        prefix.join("envs").join(selected)
    };
    Selection::Installations(vec![environment])
}
