//! What a Python launcher's version probe without `--trust` receives of the environment its command runs with
//! ([`super::find_trusted_on`]).

use std::{borrow::Cow, collections::BTreeMap, path::Path};

/// Names a version probe receives beside [`crate::environment::PREPARE_VARIABLES`]' and the runner's own (`PATH`,
/// `SystemRoot`, Windows' machine-wide ones, the locale and time zone): an activated virtual environment's. Names
/// starting with one of [`PROBE_ALLOWED_PREFIXES`] are received too. No other grant reaches the probe, as doctor's NuGet
/// probe passes on only those it lists (`LOCATING` in `doctor/dotnet/nuget.rs`).
const PROBE_ALLOWED: [&str; 1] = ["VIRTUAL_ENV"];

/// The prefixes of the variables that select the Python a version manager's shim runs (`PYENV_VERSION`,
/// `ASDF_PYTHON_VERSION`, `MISE_PYTHON_VERSION`), which a version probe receives.
const PROBE_ALLOWED_PREFIXES: [&str; 10] = [
    "PYENV_", "ASDF_", "MISE_", "RTX_", "UV_", "PIPENV_", "POETRY_", "RYE_", "HATCH_", "CONDA_",
];

/// Variables a version probe never receives, even when [`PROBE_ALLOWED`] or its prefixes would admit them, so widening
/// those never readmits one: each makes a shell (a shim's `sh`) or Python run code it names before the launcher
/// answers. `SHELLOPTS` or `BASHOPTS` can turn on `xtrace`, which runs a command substitution in `PS4`; `PYTHONUSERBASE`
/// names a user site whose `.pth` files Python runs. The `PYTHON` ones matter only to a shim that runs Python before it
/// answers: an interpreter asked `--version` ignores them. Names starting with one of [`PROBE_DENIED_PREFIXES`] are
/// denied too.
const PROBE_DENIED: [&str; 10] = [
    "BASH_ENV",
    "ENV",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "PYTHONSTARTUP",
    "PYTHONPATH",
    "PYTHONHOME",
    "PYTHONINSPECT",
    "PYTHONUSERBASE",
];

/// The prefixes of the dynamic loaders' variables, which a version probe never receives: `LD_` (`LD_PRELOAD`, and
/// FreeBSD's `LD_32_PRELOAD` and `LD_LIBMAP`) and macOS's `DYLD_` (`DYLD_INSERT_LIBRARIES`).
const PROBE_DENIED_PREFIXES: [&str; 2] = ["LD_", "DYLD_"];

/// `environment`, a command's in the checkout at `root`, as a version probe without `--trust` receives it: the runner's
/// own variables, and of the rest only those [`allowed`], never one [`denied`], and only when every absolute path in
/// its value is outside the repository ([`outside`]). A name is matched in uppercase on `windows`, as Windows reads it
/// in any case.
pub(super) fn environment(environment: &BTreeMap<String, String>, root: &Path, windows: bool) -> BTreeMap<String, String> {
    environment
        .iter()
        .filter(|(name, value)| {
            let own = runners_own(name, windows);
            admits(name, windows, |name| own || allowed(name)) && (own || outside(value, root))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// Whether a probe may receive `name`: one `allowed` admits, as matched on `windows`, that isn't [`denied`] all the
/// same, whatever `allowed` admits.
pub(super) fn admits(name: &str, windows: bool, allowed: impl Fn(&str) -> bool) -> bool {
    let name = folded(name, windows);
    allowed(&name) && !denied(&name)
}

/// `name` as matched on `windows`: in uppercase there.
fn folded(name: &str, windows: bool) -> Cow<'_, str> {
    if windows {
        Cow::Owned(name.to_ascii_uppercase())
    } else {
        Cow::Borrowed(name)
    }
}

/// Whether `name`, as matched ([`folded`]), is one of the runner's own variables, whose values are the same for every
/// user and run, or this process's `PATH` (which the probe keeps only outside the repository) and `SystemRoot`.
fn runners_own(name: &str, windows: bool) -> bool {
    let name = folded(name, windows);
    crate::runtime::BASE
        .into_iter()
        .chain(crate::runtime::WINDOWS_MACHINE.into_iter().filter(|_| windows))
        .chain(crate::runtime::FIXED.into_iter().map(|(fixed, _)| fixed))
        .any(|own| folded(own, windows) == name)
}

/// Whether `name`, as matched ([`folded`]), is in [`crate::environment::PREPARE_VARIABLES`] or [`PROBE_ALLOWED`], or
/// starts with one of [`PROBE_ALLOWED_PREFIXES`].
fn allowed(name: &str) -> bool {
    crate::environment::PREPARE_VARIABLES.contains(&name)
        || PROBE_ALLOWED.contains(&name)
        || PROBE_ALLOWED_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// Whether `name`, as matched ([`folded`]), is in [`PROBE_DENIED`] or starts with one of [`PROBE_DENIED_PREFIXES`].
fn denied(name: &str) -> bool {
    PROBE_DENIED.contains(&name) || PROBE_DENIED_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// Whether every absolute path in `value`, a path or a list of them split with this platform's separator, is outside the
/// checkout at `root` (where the command runs, in it), its repository's Git directory and every checkout of it, as
/// named and with links resolved, without regard to case on Windows ([`projections_extractor_sdk::programs::beyond`]).
/// One that can't be resolved isn't, so a value that only looks like a path (a proxy's URL) is dropped too. A relative
/// one is kept: it resolves in the probe's fresh directory.
fn outside(value: &str, root: &Path) -> bool {
    std::env::split_paths(value)
        .filter(|path| path.is_absolute())
        .all(|path| projections_extractor_sdk::programs::beyond(&path, &[root]))
}
