//! Holding the extractor fixed (`--hold-extractor`): a commit whose lockfiles differ from the working tree's runs over
//! the working tree's installed packages, and so with the extractor they hold, rather than its own. Without it, a side
//! that needs its own packages installed and can't install them (remote use is off, or `--offline`) fails the
//! comparison ([`super::not_installed::InstallNeedsNetwork`], docs/runner/network.md).

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use serde_json::Value;

use super::{Runner, revision::Revision};

/// The variable that holds the extractor fixed, as `--hold-extractor` does, when it is set to anything but empty, `0`,
/// `false`, `no` or `off`.
pub const HOLD_EXTRACTOR_VARIABLE: &str = "PROJECTIONS_HOLD_EXTRACTOR";

/// Whether `--hold-extractor` was passed to this process.
static HOLD_FLAG: AtomicBool = AtomicBool::new(false);

/// Holds the extractor fixed for every run in this process: `--hold-extractor`.
pub fn set(hold: bool) {
    HOLD_FLAG.store(hold, Ordering::SeqCst);
}

/// Whether this process holds the extractor fixed: `--hold-extractor`, or [`HOLD_EXTRACTOR_VARIABLE`].
pub fn held() -> bool {
    HOLD_FLAG.load(Ordering::SeqCst) || std::env::var(HOLD_EXTRACTOR_VARIABLE).is_ok_and(|value| crate::network::truthy(&value))
}

impl Runner {
    /// Whether this run holds the extractor fixed for `examined`: a commit whose own Node packages it would otherwise
    /// install runs over the working tree's instead, so no extraction made with its own (the cache's, or CI's) stands
    /// for it.
    pub(super) fn held_for(&self, examined: &Revision, definition: &Value) -> Result<bool> {
        Ok(self.holds_extractor()
            && examined.is_commit()
            && self
                .node_install(examined, definition, &self.borrowed_lockfiles_for(examined, definition)?)
                .is_some())
    }
}
