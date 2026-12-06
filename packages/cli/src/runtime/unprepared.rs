//! The environment's prepare steps an untrusted run doesn't run: they run repository code, so only with `--trust`.

use crate::environment::Environment;

use super::{Runner, placement::Placement, revision::Revision};

/// The declared prepare steps that don't run, since this run isn't trusted, named: `the prepare step build in …`.
/// None when it is trusted or the environment declares none.
pub(super) fn steps(environment: Option<&Environment>, trust: bool) -> Option<String> {
    let environment = environment.filter(|environment| !trust && !environment.prepare.is_empty())?;
    let ids: Vec<&str> = environment.prepare.iter().map(|step| step.id.as_str()).collect();
    let plural = if ids.len() == 1 { "" } else { "s" };
    Some(format!("the prepare step{plural} {} in {}", ids.join(", "), environment.path))
}

/// What a run without its prepare steps says about them: what they prepare is missing, so it is approximate.
pub(super) fn limitation(steps: &str) -> String {
    format!(
        "Approximate: {steps} didn't run, since prepare steps run repository code, which needs --trust; what they prepare is missing here. Rerun with --trust to run them."
    )
}

/// An extraction's failure, saying first that the prepare steps didn't run when they didn't: what failed may be what
/// they prepare.
pub(super) fn explain(unprepared: Option<&str>, error: anyhow::Error) -> anyhow::Error {
    match unprepared {
        Some(steps) => error.context(format!(
            "{steps} didn't run, since prepare steps run repository code, which needs --trust, and the extraction failed without what they prepare. Rerun with --trust"
        )),
        None => error,
    }
}

impl Runner {
    /// Whether this run reads past its environment's prepare steps: an untrusted toolchain extraction whose
    /// definition's environment (`program`'s) declares any. Its result is never read from the cache, which may hold
    /// one made with them, or before they were declared.
    pub(super) fn skips_preparation(&self, program: &Revision, files_only: bool) -> anyhow::Result<bool> {
        if self.trust || files_only {
            return Ok(false);
        }
        Ok(self
            .environment_of(program)?
            .is_some_and(|environment| !environment.prepare.is_empty()))
    }
}

impl Placement {
    /// Whether its extraction may be reused: not stale, nor run without what an install or a prepare step would
    /// have put there, so a later run does it again.
    pub(super) fn cacheable(&self) -> bool {
        self.fidelity != "stale" && !self.install_failed && self.unprepared.is_none()
    }
}
