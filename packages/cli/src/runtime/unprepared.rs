//! The environment's prepare steps an untrusted run doesn't run: they run repository code, so only with `--trust`.

use crate::environment::{Environment, Step};
use crate::limitation::Limitation;

use super::{Runner, placement::Placement, revision::Revision};

/// The prepare steps the definition runs (`selected`, of `environment`) that don't, since this run isn't trusted,
/// named: `the prepare step build in …`. None when it is trusted or runs none.
pub(super) fn steps(selected: &[&Step], environment: Option<&Environment>, trust: bool) -> Option<String> {
    let environment = environment.filter(|_| !trust && !selected.is_empty())?;
    let ids: Vec<&str> = selected.iter().map(|step| step.id.as_str()).collect();
    let plural = if ids.len() == 1 { "" } else { "s" };
    Some(format!("the prepare step{plural} {} in {}", ids.join(", "), environment.path))
}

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

/// What a run without its `selected` prepare steps of `environment` says about them: what they prepare is missing, so
/// it is approximate. `None` when they run.
pub(super) fn limitation(selected: &[&Step], environment: Option<&Environment>, trust: bool) -> Option<Limitation> {
    let environment = environment.filter(|_| !trust && !selected.is_empty())?;
    let ids: Vec<String> = selected.iter().map(|step| step.id.clone()).collect();
    Some(crate::limitation::unprepared(&ids, &environment.path))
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
    /// definition's environment (`program`'s) declares steps it runs. Its result is never read from
    /// the cache, which may hold one made with them, or before they were declared.
    pub(super) fn skips_preparation(&self, program: &Revision, definition: &serde_json::Value, files_only: bool) -> anyhow::Result<bool> {
        Ok(!self.skipped_steps(program, definition, files_only)?.is_empty())
    }

    /// The IDs of the prepare steps an untrusted run of `definition`, from `program`, would need and skips: none when
    /// it is trusted, only reads files, or its environment declares none it runs.
    pub(super) fn skipped_steps(
        &self,
        program: &Revision,
        definition: &serde_json::Value,
        files_only: bool,
    ) -> anyhow::Result<Vec<String>> {
        if self.trust || files_only {
            return Ok(Vec::new());
        }
        Ok(self.environment_of(program)?.map_or_else(Vec::new, |environment| {
            crate::environment::selected(definition, &environment.prepare)
                .iter()
                .map(|step| step.id.clone())
                .collect()
        }))
    }
}

impl Placement {
    /// Whether its extraction may be reused: not stale, nor run without what an install or a prepare step would
    /// have put there, so a later run does it again, nor lent the working tree's installed packages.
    pub(super) fn cacheable(&self) -> bool {
        self.fidelity != "stale" && !self.install_failed && self.unprepared.is_none() && self._lent.iter().all(|lent| !lent.lent())
    }
}
