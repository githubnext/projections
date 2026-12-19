//! Sizes and names the runtime's failure reporting uses.

/// The most characters a failed process's reason keeps in the run's log line that names it: a reason is one line
/// someone reads.
pub(super) const MAX_REASON_CHARS: usize = 1000;

/// The most characters of an extractor's summary a shared diagnostic keeps: bounded apart from its first error's
/// location and code and the reference to the run's log, which are always kept whole after it.
pub(super) const MAX_SHARED_SUMMARY_CHARS: usize = 500;

/// How many characters of a shared diagnostic's start [`super::shortened`] keeps when it cuts one without an envelope's
/// suffix it can keep whole: enough to say what failed; the rest of what fits is its end.
pub(super) const SHORTENED_START_CHARS: usize = 100;

/// The fewest characters of an envelope's summary [`super::shortened`] keeps before its suffix (its first error's
/// location and code and where the run's log is): a suffix that leaves less room is cut from its start instead.
pub(super) const SHORTENED_MIN_SUMMARY_CHARS: usize = 40;

/// What starts an envelope's suffix, after its summary: its first error ([`projections_extractor_sdk::Failed::envelope`])
/// or, without one, the sentence naming the run's log ([`super::shared_reason`]).
pub(super) const ENVELOPE_SUFFIX_STARTS: &[&str] = &[" First: ", " What the tool said is in ", " It didn't report why: "];

/// The most bytes of a failed process's stderr the run's log repeats (its start and end when it is longer), as the
/// CLI's own error report keeps.
pub(super) const LOGGED_STDERR_BYTES: usize = 64 * 1024;

/// The variable GitHub Actions sets to `true` in every job, where a line of a step's output can be a workflow command.
pub(super) const GITHUB_ACTIONS: &str = "GITHUB_ACTIONS";
