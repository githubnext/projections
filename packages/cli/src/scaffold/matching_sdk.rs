//! Where the `@githubnext/projections-sdk` that matches this CLI is, so the fixes `doctor` and `check` give a renderer
//! package on another SDK name the tarball to install: the one `PROJECTIONS_RENDERER_PACKAGES` holds, the one shipped in
//! the `packages` directory beside the executable (as the rolling `cli-main` build ships it), this CLI's release's, or a
//! development build's checkout pack, in that order.

use super::VERSION;
use super::package::{CHECKOUT_TARBALL, RENDERER_PACKAGES_VARIABLE, VENDOR_DIRECTORY, directory_tarball, release_tarball, source_checkout};
use crate::check::shell_word;
use std::path::{Path, PathBuf};

/// The directory beside the executable that a build shipped with its renderer SDK holds the SDK's tarball in.
pub const SHIPPED_PACKAGES: &str = "packages";

/// Where a tarball of the matching SDK on this machine was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalSdk {
    /// In the directory `PROJECTIONS_RENDERER_PACKAGES` names, which takes precedence, as it does for `init`.
    Variable,
    /// In the [`SHIPPED_PACKAGES`] directory beside the executable.
    Shipped,
    /// Packed in the source checkout of the development build running.
    Checkout,
}

/// The `@githubnext/projections-sdk` that matches this CLI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchingSdk {
    /// A tarball on this machine, which may not be packed yet (`Variable` and `Checkout` name where it belongs).
    Local { tarball: PathBuf, found: LocalSdk },
    /// The tarball attached to this CLI's release, by URL.
    Release(String),
    /// None known: a development build outside its checkout with no pack, whose version no release has.
    Unknown,
}

/// The matching SDK for a build of `version`, given the directory `PROJECTIONS_RENDERER_PACKAGES` names (`variable`),
/// the executable's directory and a development build's source checkout. The variable's directory wins, as it does for
/// `init`; then a tarball shipped beside the executable; then a release's URL, which only a release has; then the
/// checkout's pack.
pub fn matching_sdk(version: &str, variable: Option<&Path>, executable_directory: Option<&Path>, checkout: Option<&Path>) -> MatchingSdk {
    if let Some(directory) = variable {
        return MatchingSdk::Local {
            tarball: directory_tarball(directory, version),
            found: LocalSdk::Variable,
        };
    }
    let shipped = executable_directory.map(|directory| directory_tarball(&directory.join(SHIPPED_PACKAGES), version));
    if let Some(tarball) = shipped.filter(|tarball| tarball.is_file()) {
        return MatchingSdk::Local {
            tarball,
            found: LocalSdk::Shipped,
        };
    }
    if !version.contains("-dev.") {
        return MatchingSdk::Release(release_tarball(VERSION));
    }
    checkout.map_or(MatchingSdk::Unknown, |checkout| MatchingSdk::Local {
        tarball: checkout.join(CHECKOUT_TARBALL),
        found: LocalSdk::Checkout,
    })
}

/// [`matching_sdk`] for this process: its `PROJECTIONS_RENDERER_PACKAGES`, the directory of its executable (through any
/// symlink, such as `~/.local/bin/projections`) and its source checkout.
pub fn this_matching_sdk() -> MatchingSdk {
    // Resolved against the working directory now, as the instructions run elsewhere (the pack in the CLI's checkout).
    let variable = std::env::var_os(RENDERER_PACKAGES_VARIABLE)
        .filter(|directory| !directory.is_empty())
        .and_then(|directory| std::path::absolute(PathBuf::from(directory)).ok());
    let executable = std::env::current_exe()
        .ok()
        .and_then(|path| projections_extractor_sdk::canonical(&path).ok());
    let directory = executable.as_deref().and_then(Path::parent);
    matching_sdk(crate::VERSION, variable.as_deref(), directory, source_checkout().as_deref())
}

/// How the renderer package shown as `shown` installs `sdk`: what to do first, if anything, and what to `npm install`.
/// A local tarball is copied into its `vendor/` directory and installed from there, so it installs from any clone, as
/// `init` vendors one outside the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    /// What to do before installing, such as copying the tarball in, ending without punctuation.
    pub first: Option<String>,
    /// What `npm install` takes.
    pub specifier: String,
}

impl MatchingSdk {
    /// How the renderer package shown as `shown` installs it.
    pub fn install(&self, shown: &str) -> Install {
        match self {
            MatchingSdk::Release(url) => Install {
                first: None,
                specifier: url.clone(),
            },
            MatchingSdk::Unknown => Install {
                first: None,
                specifier: "<the tarball npm pack --workspace packages/sdk makes in the checkout this projections was built from>"
                    .to_owned(),
            },
            MatchingSdk::Local { tarball, found } => {
                let file = tarball
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                let copy = format!("copy {} ({}) into {shown}/{VENDOR_DIRECTORY}/", tarball.display(), found.words());
                let first = match (tarball.is_file(), found.packing(tarball)) {
                    (false, Some(packing)) => format!("{packing}, then {copy}"),
                    _ => copy,
                };
                Install {
                    first: Some(first),
                    specifier: format!("./{VENDOR_DIRECTORY}/{file}"),
                }
            }
        }
    }
}

impl LocalSdk {
    /// Where the tarball was found, in words.
    fn words(self) -> String {
        match self {
            LocalSdk::Variable => format!("the SDK tarball in {RENDERER_PACKAGES_VARIABLE}"),
            LocalSdk::Shipped => "the SDK tarball shipped beside this projections".to_owned(),
            LocalSdk::Checkout => "the SDK tarball packed in this development build's checkout".to_owned(),
        }
    }

    /// How to make `tarball` when it isn't packed yet; `None` for one shipped, which is found only when it exists.
    fn packing(self, tarball: &Path) -> Option<String> {
        let directory = tarball.parent().map_or_else(String::new, |path| path.display().to_string());
        match self {
            LocalSdk::Variable => Some(format!(
                "pack it into {directory} first with npm pack --workspace packages/sdk --pack-destination {} in the checkout this projections was built from",
                shell_word(&directory)
            )),
            LocalSdk::Checkout => tarball
                .ancestors()
                .nth(3)
                .map(|checkout| format!("pack it first with npm run tools -- install --only npm in {}", checkout.display())),
            LocalSdk::Shipped => None,
        }
    }
}
