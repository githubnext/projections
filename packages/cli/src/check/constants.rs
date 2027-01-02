//! The times `projections check` holds its renderer checks to ([`super::budget`]).

use std::time::Duration;

/// The least time the renderer checks get on a scenario, however fast its first render, which also bounds opening the
/// stage and reloading it.
pub const CHECKS_TIMEOUT: Duration = Duration::from_secs(120);

/// The most time the renderer checks get on a scenario by default, however slow its first render: fifteen minutes.
pub const MAX_CHECKS_BUDGET: Duration = Duration::from_secs(900);

/// What each check of a scenario gets by default, beyond its renders ([`RENDERS_PER_CHECK`]): the time a check spends
/// waiting on the renderer's frames and answering the probe, whatever the document. Measured at 0.25 to 0.7 s a check on
/// a fast machine, and about 2.3 s, renders included, on an idle 2-CPU one.
pub const CHECK_ALLOWANCE: Duration = Duration::from_secs(3);

/// How many first renders each check of a scenario gets by default: a comparison's checks load at most 1.2 frames a
/// check (64 for 53 checks), each costing at most the first render, which also lays out what the later ones reuse.
pub const RENDERS_PER_CHECK: u32 = 3;

/// The most pages of one browser a scenario's renderer checks run in at once, each running every third check: the
/// checks mostly wait on the frames they load, which three pages wait on together. Fewer on a machine with fewer
/// processors, and never more than there are checks to run.
pub const CHECK_PAGES: usize = 3;

/// How often a running check run's progress is read.
pub const PROGRESS_POLL: Duration = Duration::from_millis(250);

/// How long one read of a check run's progress may take: the page answers between checks' steps, so one that takes
/// longer is busy, not done.
pub const PROGRESS_RESPONSE: Duration = Duration::from_secs(30);

/// How long a page that didn't answer a progress read by its scenario's budget's end gets to answer once more: a page
/// that stops answering takes the rest of the budget, and the pages read after it would otherwise be read too late.
pub const FINAL_READ: Duration = Duration::from_secs(1);

/// Below this, a report says a time to a tenth of a second: a check that just started has run for less than one.
pub const TENTHS_BELOW: Duration = Duration::from_secs(10);

/// The characters of a commit ID a CI skip names it by.
pub(super) const SHORT_COMMIT: usize = 12;

/// The largest comparator file `check --static` reads, as extraction reads them (1 MiB).
pub(super) const COMPARATOR_BYTES: usize = 1024 * 1024;

/// The largest single-document renderer `check` reads, as a renderer bundle may be (64 MiB).
pub(super) const RENDERER_DOCUMENT_BYTES: usize = 64 * 1024 * 1024;
