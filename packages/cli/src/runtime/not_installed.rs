//! Why a commit whose lockfiles differ from the working tree's borrowed the working tree's Node packages rather than
//! installing its own, and what to do about it.

use super::revision::named_paths;

/// Why a commit whose lockfiles differ from the working tree's didn't get its own Node packages installed.
#[derive(Clone, Copy)]
pub(super) enum NotInstalled<'a> {
    /// Installing them failed, for this reason.
    Failed(&'a str),
    /// The network gate refused the install ([`crate::network`]).
    Refused(crate::network::Refusal),
    /// An untrusted run doesn't install them, though a trusted one with remote use could.
    Untrusted,
    /// Nothing declares how: its extractor doesn't read them, and the repository declares no prepare steps.
    Undeclared,
}

impl NotInstalled<'_> {
    /// What to do so a workspace installs the commit's own, leading into where to declare prepare steps.
    pub(super) fn remedy(self) -> &'static str {
        match self {
            Self::Refused(crate::network::Refusal::Offline) => {
                "Installing this commit's own Node packages needs the network, which --offline turns off. Run without it, with --remote, or declare prepare steps in"
            }
            Self::Refused(crate::network::Refusal::NotRemote) => {
                "Pass --remote to install this commit's own Node packages with scripts disabled (they may download from your registry), or declare prepare steps in"
            }
            Self::Untrusted => {
                "Pass --trust and --remote to install this commit's own Node packages with scripts disabled, or declare prepare steps in"
            }
            Self::Failed(_) | Self::Undeclared => "Declare prepare steps in",
        }
    }
}

/// What a failed run says it borrowed (see [`super::placement::Placement`]'s `borrowed`): the working tree's installed packages, for a
/// commit whose lockfiles (`differing`) differ from them, and why its own weren't installed. `None` when they match.
pub(super) fn borrowed_note(differing: &[String], why: &NotInstalled<'_>) -> Option<String> {
    if differing.is_empty() {
        return None;
    }
    let lockfiles = named_paths(differing);
    let used = format!("This commit's lockfiles differ from the working tree's ({lockfiles}), and it used the working tree's packages");
    Some(match why {
        NotInstalled::Failed(reason) => format!(
            "This commit's lockfiles differ from the working tree's ({lockfiles}), and installing its own packages failed ({reason}), so it used the working tree's."
        ),
        NotInstalled::Refused(refusal) => format!("{used}: installing its own was refused, as {}.", refusal.reason()),
        NotInstalled::Untrusted => format!("{used}, as an untrusted run doesn't install its own: --trust and --remote install them."),
        NotInstalled::Undeclared => {
            format!("{used}: declare prepare steps in .github/projections/environment.json so a workspace installs its own.")
        }
    })
}
