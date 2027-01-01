//! The environment's prepare steps a definition runs.

use crate::environment::{Environment, Step};

use super::placement::Placement;

/// The prepare steps of the definition's `environment` it runs: none without one.
pub(super) fn selected<'a>(definition: &serde_json::Value, environment: Option<&'a Environment>) -> Vec<&'a Step> {
    environment.map_or_else(Vec::new, |environment| {
        crate::environment::selected(definition, &environment.prepare)
    })
}

/// The options that run a definition's `selected` steps of `environment`: none named when they are all of them. Steps
/// after one that runs are marked due for every definition all the same.
pub(super) fn options(selected: &[&Step], environment: &Environment) -> crate::environment::Options {
    let steps = if selected.len() == environment.prepare.len() {
        Vec::new()
    } else {
        selected.iter().map(|step| step.id.clone()).collect()
    };
    crate::environment::Options { force: false, steps }
}

impl Placement {
    /// Whether its extraction may be reused: not stale, nor run without what an install would have put there, so a
    /// later run does it again, nor lent the working tree's installed packages.
    pub(super) fn cacheable(&self) -> bool {
        self.fidelity != "stale" && !self.install_failed && self._lent.iter().all(|lent| !lent.lent())
    }
}
