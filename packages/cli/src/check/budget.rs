//! How long a scenario's renderer checks may take, and what `projections check` reports when they run out of it.
//!
//! How long checks take depends on the renderer, the data and the machine, which an entity count measures only one of:
//! a 9-job workflow graph timed out where a 1,573-entity API list passed. The scenario's first render, which the checks
//! make before any of them to read the renderer's modes, measures all three where check runs, so a scenario's budget is
//! [`RENDERS_PER_BUDGET`] first renders, never below [`CHECKS_TIMEOUT`] and never above [`MAX_CHECKS_BUDGET`].
//! `--timeout` overrides it. When it runs out, the checks that finished keep their results, and only the one still
//! running fails, with its time and a command to rerun just it ([`RanOut::check`]).

use super::constants::{CHECKS_TIMEOUT, MAX_CHECKS_BUDGET, RENDERS_PER_BUDGET, TENTHS_BELOW};
use serde_json::{Value, json};
use std::time::Duration;

/// Where a scenario's budget comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget {
    /// `--timeout`, as given.
    Given(Duration),
    /// [`RENDERS_PER_BUDGET`] of the scenario's first render, once it's measured; until then, the most it could be.
    Measured,
}

impl Budget {
    /// `--timeout` when given, else measured.
    pub fn new(given: Option<Duration>) -> Self {
        given.map_or(Self::Measured, Self::Given)
    }

    /// The time the checks may take, given the first render's time once it's known.
    pub fn limit(self, first_render: Option<Duration>) -> Duration {
        match (self, first_render) {
            (Self::Given(given), _) => given,
            (Self::Measured, Some(render)) => (render * RENDERS_PER_BUDGET).clamp(CHECKS_TIMEOUT, MAX_CHECKS_BUDGET),
            (Self::Measured, None) => MAX_CHECKS_BUDGET,
        }
    }

    /// The budget, as a report says where it came from: `95 s, 60 × the first render's 1.6 s`.
    pub fn describe(self, first_render: Option<Duration>) -> String {
        let limit = self.limit(first_render);
        let seconds = limit.as_secs();
        match (self, first_render) {
            (Self::Given(_), _) => format!("{seconds} s, --timeout"),
            (Self::Measured, None) => format!("{seconds} s, the most, as the first render never finished"),
            (Self::Measured, Some(_)) if limit == CHECKS_TIMEOUT => format!("{seconds} s, the least"),
            (Self::Measured, Some(_)) if limit == MAX_CHECKS_BUDGET => format!("{seconds} s, the most"),
            (Self::Measured, Some(render)) => format!(
                "{seconds} s, {RENDERS_PER_BUDGET} × the first render's {:.1} s",
                render.as_secs_f64()
            ),
        }
    }
}

/// A scenario whose checks ran out of their budget: the check running then, if one was, with how long it had run.
#[derive(Clone, Debug)]
pub struct RanOut {
    pub budget: Budget,
    pub first_render: Option<Duration>,
    /// The running check's ID, title and time so far.
    pub running: Option<(String, String, Duration)>,
}

/// The ID of the result that stands for a run that ran out with no check running (before the first render finished,
/// or between two checks): no check of the renderer, so never rerun with `--only`.
pub const BUDGET_CHECK: &str = "budget";

impl RanOut {
    /// The failed result that stands for the run running out: the running check's, saying how long it ran, else one
    /// for the budget itself ([`BUDGET_CHECK`]).
    pub fn check(&self) -> Value {
        let budget = self.budget.describe(self.first_render);
        match &self.running {
            Some((id, title, elapsed)) => json!({
                "id": id, "title": title, "status": "fail", "durationMs": elapsed.as_millis() as u64,
                "details": [format!("still running after {}, when the scenario's budget ({budget}) ran out", seconds(*elapsed))],
            }),
            None => json!({
                "id": BUDGET_CHECK, "title": "Budget", "status": "fail", "durationMs": 0,
                "details": [format!("the scenario's budget ({budget}) ran out before a check started")],
            }),
        }
    }

    /// What a scenario's summary adds: the budget ran out, and the checks after the running one weren't run.
    pub fn summary(&self) -> String {
        format!(
            "before the budget ({}) ran out; the checks after it weren't run",
            self.budget.describe(self.first_render)
        )
    }
}

/// A time as a report says it: `41 s`, or `0.4 s` below [`TENTHS_BELOW`].
fn seconds(time: Duration) -> String {
    if time < TENTHS_BELOW {
        format!("{:.1} s", time.as_secs_f64())
    } else {
        format!("{} s", time.as_secs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scenarios_budget_is_sixty_first_renders_within_bounds() {
        let measured = |millis| Budget::Measured.limit(Some(Duration::from_millis(millis)));
        // aspire's 9-job workflow graph and jellyfin's 427-row table alike: by what one render takes here.
        assert_eq!(measured(1_600), Duration::from_secs(120));
        assert_eq!(measured(4_000), Duration::from_secs(240));
        assert_eq!(measured(33_000), MAX_CHECKS_BUDGET);
        // Never below the least, and the most until the first render is measured.
        assert_eq!(measured(100), CHECKS_TIMEOUT);
        assert_eq!(Budget::Measured.limit(None), MAX_CHECKS_BUDGET);
        // --timeout applies as given.
        let given = Budget::new(Some(Duration::from_secs(30)));
        assert_eq!(given.limit(Some(Duration::from_secs(10))), Duration::from_secs(30));
        assert_eq!(
            Budget::Measured.describe(Some(Duration::from_millis(4_000))),
            "240 s, 60 × the first render's 4.0 s"
        );
    }

    #[test]
    fn running_out_fails_only_the_running_check() {
        let ran_out = RanOut {
            budget: Budget::Measured,
            first_render: Some(Duration::from_millis(4_000)),
            running: Some(("relationships".into(), "Relationships drawn".into(), Duration::from_secs(41))),
        };
        let check = ran_out.check();
        assert_eq!(
            (check["id"].as_str(), check["status"].as_str()),
            (Some("relationships"), Some("fail"))
        );
        assert_eq!(
            check["details"][0],
            "still running after 41 s, when the scenario's budget (240 s, 60 × the first render's 4.0 s) ran out"
        );
        let between = RanOut { running: None, ..ran_out };
        assert_eq!(between.check()["id"], BUDGET_CHECK);
    }
}
