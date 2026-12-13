//! How long a scenario's renderer checks may take, and what `projections check` reports when they run out of it.
//!
//! A scenario's checks spend their time two ways: loading the renderer's frames (a comparison's ~53 checks load ~60,
//! an extraction's ~27), each costing at most the scenario's first render, and waiting on the frames they load and the
//! probe's answers, which costs each check about the same whatever the document. Measured on the repository's own
//! projections, a scenario's checks took from 4 first renders (a graph whose first render lays out what the later ones
//! reuse) to 237 (a small API list, where the waiting is nearly all of it), so no multiple of the first render alone
//! fits: 60 of them fell below every small and medium scenario, and the flat 2-minute floor under it ran out on slower
//! runners. So a scenario's budget is, for each check it runs, [`CHECK_ALLOWANCE`] and [`RENDERS_PER_CHECK`] first
//! renders, never below [`CHECKS_TIMEOUT`] and never above [`MAX_CHECKS_BUDGET`]: it grows with what the run measures
//! (how many checks, how long a render takes on this renderer, data and machine) and is still a ceiling known from the
//! first render on. `--timeout` overrides it. When it runs out, the checks that finished keep their results, and only
//! the one still running fails, with its time and a command to rerun just it ([`RanOut::check`]).

use super::constants::{CHECK_ALLOWANCE, CHECKS_TIMEOUT, MAX_CHECKS_BUDGET, RENDERS_PER_CHECK, TENTHS_BELOW};
use serde_json::{Value, json};
use std::time::Duration;

/// What a scenario's check run has measured that its budget grows with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measured {
    /// How many checks the run runs.
    pub checks: u32,
    pub first_render: Duration,
}

/// Where a scenario's budget comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget {
    /// `--timeout`, as given.
    Given(Duration),
    /// For each check, [`CHECK_ALLOWANCE`] and [`RENDERS_PER_CHECK`] of the scenario's first render, once it's
    /// measured; until then, the most it could be.
    Measured,
}

impl Budget {
    /// `--timeout` when given, else measured.
    pub fn new(given: Option<Duration>) -> Self {
        given.map_or(Self::Measured, Self::Given)
    }

    /// The time the checks may take, given what the run has measured once the first render has finished.
    pub fn limit(self, measured: Option<Measured>) -> Duration {
        match (self, measured) {
            (Self::Given(given), _) => given,
            (Self::Measured, Some(Measured { checks, first_render })) => {
                ((CHECK_ALLOWANCE + first_render * RENDERS_PER_CHECK) * checks).clamp(CHECKS_TIMEOUT, MAX_CHECKS_BUDGET)
            }
            (Self::Measured, None) => MAX_CHECKS_BUDGET,
        }
    }

    /// The budget, as a report says where it came from: `221 s, 53 checks × (3 s + 3 × the first render's 0.4 s)`.
    pub fn describe(self, measured: Option<Measured>) -> String {
        let limit = self.limit(measured);
        let seconds = limit.as_secs();
        match (self, measured) {
            (Self::Given(_), _) => format!("{seconds} s, --timeout"),
            (Self::Measured, None) => format!("{seconds} s, the most, as the first render never finished"),
            (Self::Measured, Some(_)) if limit == CHECKS_TIMEOUT => format!("{seconds} s, the least"),
            (Self::Measured, Some(_)) if limit == MAX_CHECKS_BUDGET => format!("{seconds} s, the most"),
            (Self::Measured, Some(Measured { checks, first_render })) => format!(
                "{seconds} s, {checks} checks × ({} s + {RENDERS_PER_CHECK} × the first render's {:.1} s)",
                CHECK_ALLOWANCE.as_secs(),
                first_render.as_secs_f64()
            ),
        }
    }
}

/// A scenario whose checks ran out of their budget: the check running then, if one was, with how long it had run.
#[derive(Clone, Debug)]
pub struct RanOut {
    pub budget: Budget,
    pub measured: Option<Measured>,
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
        let budget = self.budget.describe(self.measured);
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
            self.budget.describe(self.measured)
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

    fn measured(checks: u32, first_render_ms: u64) -> Option<Measured> {
        Some(Measured {
            checks,
            first_render: Duration::from_millis(first_render_ms),
        })
    }

    #[test]
    fn a_scenarios_budget_grows_with_its_checks_and_first_render_within_bounds() {
        let limit = |checks, millis| Budget::Measured.limit(measured(checks, millis));
        // The self-authoring-sdk comparison: 53 checks of a 2,605-entity API list, whose first render took 0.4 s.
        assert_eq!(limit(53, 400), Duration::from_secs(53 * 3) + Duration::from_millis(53 * 1_200));
        assert_eq!(
            Budget::Measured.describe(measured(53, 400)),
            "222 s, 53 checks × (3 s + 3 × the first render's 0.4 s)"
        );
        // Fewer checks (`--only`) get less, never below the least; a slow first render gets more, never above the most.
        assert_eq!(limit(1, 400), CHECKS_TIMEOUT);
        assert_eq!(limit(53, 22_000), MAX_CHECKS_BUDGET);
        // The most until the first render is measured.
        assert_eq!(Budget::Measured.limit(None), MAX_CHECKS_BUDGET);
        // --timeout applies as given.
        let given = Budget::new(Some(Duration::from_secs(30)));
        assert_eq!(given.limit(measured(53, 10_000)), Duration::from_secs(30));
    }

    /// What a scenario's checks took on a fast machine: how many checks, the first render and the whole run, in ms.
    /// The repository's own projections, from the small lists whose time is nearly all waiting to the graphs whose
    /// first render lays out what later ones reuse (`projections check --json` with the stage's timings).
    const MEASURED: [(&str, u32, u64, u64); 14] = [
        ("agent-tools, working tree", 53, 98, 9_700),
        ("agent-tools, HEAD", 53, 72, 17_000),
        ("self-authoring-api, working tree", 53, 174, 17_100),
        ("self-authoring-api, HEAD", 53, 152, 25_700),
        ("self-authoring-sdk, working tree", 53, 314, 27_300),
        ("self-authoring-sdk, HEAD", 53, 392, 44_100),
        ("self-topology, working tree", 53, 748, 11_600),
        ("self-topology, HEAD", 53, 800, 24_100),
        ("renderer-gallery, working tree", 53, 2_078, 50_300),
        ("renderer-gallery, HEAD", 53, 1_954, 127_200),
        ("cargo-dependencies, working tree", 53, 10_145, 53_000),
        ("cargo-dependencies, HEAD", 53, 13_064, 95_700),
        ("workspace-dependencies, working tree", 53, 15_941, 59_900),
        ("workspace-dependencies, HEAD", 53, 22_146, 129_600),
    ];

    /// How much slower than the fast machine a runner may be and still finish: CI's 4-CPU runner ran the
    /// self-authoring-sdk comparison (44 s above) past 120 s, and an idle 2-CPU machine took ~125 s on small scenarios.
    const SLOWER: u32 = 3;

    #[test]
    fn every_measured_scenario_finishes_within_its_budget_on_a_slower_runner() {
        for (scenario, checks, first_render, took) in MEASURED {
            // A slower runner renders slower too, but count only the fast first render: the least the budget could be.
            let budget = Budget::Measured.limit(measured(checks, first_render));
            assert!(
                budget >= Duration::from_millis(took) * SLOWER,
                "{scenario}: a budget of {budget:?} for what took {took} ms here"
            );
        }
    }

    #[test]
    fn running_out_fails_only_the_running_check() {
        let ran_out = RanOut {
            budget: Budget::Measured,
            measured: measured(53, 4_000),
            running: Some(("relationships".into(), "Relationships drawn".into(), Duration::from_secs(41))),
        };
        let check = ran_out.check();
        assert_eq!(
            (check["id"].as_str(), check["status"].as_str()),
            (Some("relationships"), Some("fail"))
        );
        assert_eq!(
            check["details"][0],
            "still running after 41 s, when the scenario's budget (795 s, 53 checks × (3 s + 3 × the first render's 4.0 s)) ran out"
        );
        let between = RanOut { running: None, ..ran_out };
        assert_eq!(between.check()["id"], BUDGET_CHECK);
    }
}
