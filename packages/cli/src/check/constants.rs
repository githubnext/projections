//! The times `projections check` holds its renderer checks to ([`super::budget`]).

use std::time::Duration;

/// The least time the renderer checks get on a scenario, however fast its first render, which also bounds opening the
/// stage and reloading it.
pub const CHECKS_TIMEOUT: Duration = Duration::from_secs(120);

/// The most time the renderer checks get on a scenario by default, however slow its first render: fifteen minutes.
pub const MAX_CHECKS_BUDGET: Duration = Duration::from_secs(900);

/// How many first renders a scenario's checks get by default: about one for each of the ~45 checks, with room for the
/// few that load it more than once.
pub const RENDERS_PER_BUDGET: u32 = 60;

/// How often a running check run's progress is read.
pub const PROGRESS_POLL: Duration = Duration::from_millis(250);

/// How long one read of a check run's progress may take: the page answers between checks' steps, so one that takes
/// longer is busy, not done.
pub const PROGRESS_RESPONSE: Duration = Duration::from_secs(30);

/// Below this, a report says a time to a tenth of a second: a check that just started has run for less than one.
pub const TENTHS_BELOW: Duration = Duration::from_secs(10);
