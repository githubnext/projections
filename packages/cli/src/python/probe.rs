//! What a Python launcher's version probe without `--trust` receives of the environment its command runs with
//! ([`super::find_trusted_on`]).

mod selections;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    path::{Path, PathBuf},
};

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
/// denied too. `PYENV_HOOK_PATH` and `ASDF_DIR` name where pyenv and asdf source their own code from, which selecting a
/// version needs neither of, and are denied though their prefixes are allowed.
const PROBE_DENIED: [&str; 12] = [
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
    "PYENV_HOOK_PATH",
    "ASDF_DIR",
];

/// The prefixes of the dynamic loaders' variables, which a version probe never receives: `LD_` (`LD_PRELOAD`, and
/// FreeBSD's `LD_32_PRELOAD` and `LD_LIBMAP`) and macOS's `DYLD_` (`DYLD_INSERT_LIBRARIES`).
const PROBE_DENIED_PREFIXES: [&str; 2] = ["LD_", "DYLD_"];

/// `environment`, a command's in the checkout at `root`, as a version probe without `--trust` receives it: the runner's
/// own variables, and of the rest only those [`allowed`], never one [`denied`], and only when every path in its value
/// is outside the repository ([`outside`]), a `~` in it read as the `HOME` the probe gets, and a version manager's
/// selector only when the installations it picks are too ([`selections::keep_placed`]); with [`NO_USER_SITE`] always.
/// A name is matched in uppercase on `windows`, as Windows reads it in any case.
pub(super) fn environment(environment: &BTreeMap<String, String>, root: &Path, windows: bool) -> BTreeMap<String, String> {
    let admitted: Vec<(&String, &String, bool)> = environment
        .iter()
        .map(|(name, value)| (name, value, runners_own(name, windows)))
        .filter(|(name, _, own)| admits(name, windows, |name| *own || allowed(name)))
        .collect();
    // `HOME` as the probe gets it, which a `~` in another value stands for: a `~` in its own stands for nothing.
    let home = admitted
        .iter()
        .find(|(name, _, _)| folded(name, windows) == "HOME")
        .map(|(_, value, _)| value.as_str())
        .filter(|home| outside(home, root, None, windows));
    let mut received: BTreeMap<String, String> = admitted
        .into_iter()
        .filter(|(_, value, own)| *own || outside(value, root, home, windows))
        .map(|(name, value, _)| (name.clone(), value.clone()))
        .collect();
    selections::keep_placed(&mut received, root, windows);
    // A Python a shim runs before it answers never reads a user site, which may be linked into the checkout (`HOME`'s
    // `.local`), whatever was granted.
    received.insert(NO_USER_SITE.0.to_owned(), NO_USER_SITE.1.to_owned());
    received
}

/// The variable, and its value, that keeps Python from reading the user site, which a version probe always receives.
const NO_USER_SITE: (&str, &str) = ("PYTHONNOUSERSITE", "1");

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

/// Whether `name`, as matched ([`folded`]), is one of the runner's own variables, which the probe keeps because it needs
/// them to start: `PATH` (whose directories in the repository the probe leaves out), `SystemRoot` and Windows'
/// machine-wide locations, and the locale and time zone, whose values only select data to load.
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

/// Whether every path in `value` is outside the checkout at `root` (where the command runs, in it), its repository's Git
/// directory and every checkout of it, as named and with links resolved, without regard to case on Windows
/// ([`projections_extractor_sdk::programs::beyond`]). Whether a tool reads `value` as one path or as a list split with
/// this platform's separator isn't known, and a path may hold the separator (a checkout at `/tmp/project:dev`), so both
/// readings must pass. Each path is read as a tool might ([`element`]). One that can't be resolved isn't outside, so a
/// value that only looks like a path (a proxy's URL), or a list of absolute paths that isn't also one path outside, is
/// dropped too. A relative one is kept: it resolves in the probe's fresh directory.
fn outside(value: &str, root: &Path, home: Option<&str>, windows: bool) -> bool {
    let checked = |text: &str| match element(text, home, windows) {
        Element::Relative => true,
        Element::Path(path) => projections_extractor_sdk::programs::beyond(&path, &[root]),
        Element::Unresolvable => false,
    };
    checked(value) && std::env::split_paths(value).all(|path| checked(&path.to_string_lossy()))
}

/// What one element of a value names, for [`outside`].
enum Element {
    /// A relative path that stays in the probe's fresh directory, which it resolves in (or a value that isn't a path,
    /// such as `PYENV_VERSION`'s `3.12`).
    Relative,
    /// A path from the top of a file system, to check.
    Path(PathBuf),
    /// One whose location can't be told: a relative path that leaves the probe's directory (`../x`), which may lead into
    /// the checkout, a `~` with no `HOME`, another user's `~user`, a `file:` URL naming a host; on
    /// Windows, any `~`, a path from the top of whichever drive it's read on (`\x`), or one relative to another drive's
    /// working directory (`C:x`).
    Unresolvable,
}

/// The path `text` names as a tool might read it: without a leading `path:` or `file://` (and, on `windows`, the `/`
/// before a drive in `file:///C:/x`), and, elsewhere, with a leading `~` alone or before a `/` standing for `home`.
fn element(text: &str, home: Option<&str>, windows: bool) -> Element {
    let mut text = Cow::Borrowed(text);
    if let Some(rest) = strip_prefix_ignoring_case(&text, "file://") {
        if !rest.starts_with('/') {
            return Element::Unresolvable;
        }
        let drive = rest.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) && rest.as_bytes().get(2) == Some(&b':');
        text = Cow::Owned(if windows && drive { &rest[1..] } else { rest }.to_owned());
    } else if let Some(rest) = strip_prefix_ignoring_case(&text, "path:") {
        text = Cow::Owned(rest.to_owned());
    }
    if text.starts_with('~') {
        // Only `~` alone or before a `/`, on Unix: another user's home (`~user/x`) is never looked up, and on Windows,
        // where Python reads `~` as `USERPROFILE` rather than `HOME`, no `~` is.
        let own = !windows && (text == "~" || text.starts_with("~/"));
        let Some(home) = home.filter(|_| own) else {
            return Element::Unresolvable;
        };
        text = Cow::Owned(format!("{home}{}", &text[1..]));
    }
    let path = Path::new(text.as_ref());
    if path.is_absolute() {
        Element::Path(path.to_path_buf())
    } else if path.has_root()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::Prefix(_) | std::path::Component::ParentDir))
    {
        Element::Unresolvable
    } else {
        Element::Relative
    }
}

/// `text` without `prefix`, matched without regard to case, as a URL's scheme is.
fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.get(..prefix.len())
        .filter(|start| start.eq_ignore_ascii_case(prefix))
        .map(|_| &text[prefix.len()..])
}
