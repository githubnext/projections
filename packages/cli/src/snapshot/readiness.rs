//! The capture readiness rule: when the snapshot page may be captured. The page marks itself `ready`
//! (`data-projections-snapshot`) once every shown pane's renderer has acknowledged painting what it was asked at the
//! size its frame has now (the Inspector's `snapshotReadiness`, and the host's `paintedAtFrameSize`), naming the page
//! viewport its frames were painted for (`data-projections-snapshot-viewport`, `WIDTHxHEIGHT` CSS px). A capture that
//! sizes the page takes only a mark for the viewport it set: a mark from before a resize, or one the page hasn't
//! replaced yet, says nothing about the drawing at the new size, which a renderer slow to redraw (a large graph on a
//! busy machine) can show only seconds later. So does the color mode it was painted in (`data-projections-snapshot-color-mode`):
//! a capture that switched it in place (`color_modes`) takes only a mark for the color mode it switched to, and a recording that
//! stepped the playback in place (`recording`) only a mark for the step it asked for (`data-projections-snapshot-step`).
//! Nothing waits a fixed time or a fixed number of tries for it: the page
//! is read until it says it is ready at the size, or failed. A capture not ready by its deadline is `Unready`, naming
//! the size: a card saves the page as it stands with that as a warning (see `Unready::best_effort`), and the other
//! captures fail, saving nothing.

use std::{fmt, time::Duration};

use super::ColorMode;

/// The page's snapshot marker, as one reading has it; every field empty while the page can't say yet.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Mark {
    /// `ready`, `failed` or empty.
    pub state: String,
    /// The failure's message, when `failed`.
    pub error: String,
    /// The viewport the page was ready at, `WIDTHxHEIGHT` CSS px, when `ready`.
    pub viewport: String,
    /// The color mode the page was ready in, `light` or `dark`, when `ready`.
    pub color_mode: String,
    /// What the page still waits for, when it says (`data-projections-snapshot-waiting`): a renderer painted at a size
    /// its frame no longer has.
    pub waiting: String,
    /// The recording's step the page was ready for (`Step::id`), when `ready` after one.
    pub step: String,
    /// What kind of failure it is, when `failed` and the page says (`data-projections-snapshot-failure`):
    /// [`MODE_UNAVAILABLE`] for a mode the renderer lacks.
    pub failure: String,
}

/// What reads a page's [`Mark`], as `[state, error, viewport, waiting, color mode, step, failure]`.
pub(super) const MARK_EXPRESSION: &str = "(({projectionsSnapshot, projectionsSnapshotError, projectionsSnapshotViewport, \
     projectionsSnapshotWaiting, projectionsSnapshotColorMode, projectionsSnapshotStep, projectionsSnapshotFailure}) => \
     JSON.stringify([projectionsSnapshot ?? '', projectionsSnapshotError ?? '', projectionsSnapshotViewport ?? '', \
     projectionsSnapshotWaiting ?? '', projectionsSnapshotColorMode ?? '', projectionsSnapshotStep ?? '', \
     projectionsSnapshotFailure ?? '']))(document.documentElement.dataset)";

/// The kind of a page's failure when its renderer has no mode the capture asked for.
pub(super) const MODE_UNAVAILABLE: &str = "mode-unavailable";

/// A sample of the playback a recording asked the page to draw in place (`recording::step`): the name it gave the
/// request, which the page marks once ready for it, and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Step {
    pub id: String,
    pub progress: f64,
    /// 1 forward, -1 backward.
    pub direction: i8,
}

/// What a reading of the page says about capturing it now.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Readiness {
    /// Painted at the viewport the capture set, in its color mode: capture it.
    Ready,
    /// Still painting, or painted for another viewport: read it again.
    Waiting,
    /// The page failed, saying why: nothing is saved.
    Failed(PageFailed),
}

/// The message of a page that failed without saying why.
const UNEXPLAINED_FAILURE: &str = "The snapshot page failed";

/// The viewport a mark names for a page `width` by `height` CSS px (see `Mark::viewport`).
pub(super) fn viewport(width: u32, height: u32) -> String {
    format!("{width}x{height}")
}

/// The capture readiness rule (see the module): `mark` read from a page the capture sized `width` by `height` CSS px,
/// shows in `color_mode` and, when a recording asked for one, at `step`.
pub(super) fn readiness(mark: &Mark, width: u32, height: u32, color_mode: ColorMode, step: Option<&Step>) -> Readiness {
    let stepped = step.is_none_or(|step| mark.step == step.id);
    match mark.state.as_str() {
        "failed" if mark.error.is_empty() => Readiness::Failed(PageFailed::new(UNEXPLAINED_FAILURE.to_owned())),
        "failed" => Readiness::Failed(PageFailed {
            message: mark.error.clone(),
            kind: mark.failure.clone(),
        }),
        "ready" if mark.viewport == viewport(width, height) && mark.color_mode == color_mode.name() && stepped => Readiness::Ready,
        _ => Readiness::Waiting,
    }
}

/// A capture whose page wasn't ready by its deadline: why, naming the size it waited for. As an error it saves nothing;
/// a card saves the page as it stands instead, warning that it does (`best_effort`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unready(String);

impl Unready {
    /// The warning on an image of the page as it stood when the time ran out.
    pub(super) fn best_effort(&self) -> String {
        format!(
            "{}, so the image shows only what it had drawn by then; a longer --timeout may let it finish",
            self.0
        )
    }

    /// The warning on an image a wider capture, out of time, left as it was.
    pub(super) fn kept(&self) -> String {
        format!("{}, so the image is the narrower one captured before", self.0)
    }
}

impl fmt::Display for Unready {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}, so nothing was saved", self.0)
    }
}

impl std::error::Error for Unready {}

/// A page that reported a failure (`Readiness::Failed`), with its message and its kind when the page gave one
/// ([`Mark::failure`]): the capture fails, saving nothing, whenever it is read, even out of time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PageFailed {
    pub message: String,
    pub kind: String,
}

impl PageFailed {
    /// A failure of no particular kind.
    pub(super) fn new(message: String) -> Self {
        Self {
            message,
            kind: String::new(),
        }
    }
}

impl fmt::Display for PageFailed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for PageFailed {}

/// Whether `error` is a snapshot page that failed because its renderer has no mode the capture asked for, as the page
/// marks it ([`MODE_UNAVAILABLE`]).
pub fn lacks_mode(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<PageFailed>())
        .any(|failed| failed.kind == MODE_UNAVAILABLE)
}

/// `error`, from a capture whose deadline has passed (`past`, and not cancelled), as the capture out of time it is
/// (`unready`): a browser call that ran out of time after the page was ready says no more than that. A page's failure,
/// and a capture already `Unready`, stay as they are, as does any error before the deadline.
pub(super) fn out_of_time(error: anyhow::Error, past: bool, unready: impl FnOnce() -> Unready) -> anyhow::Error {
    if !past || error.downcast_ref::<PageFailed>().is_some() || error.downcast_ref::<Unready>().is_some() {
        return error;
    }
    unready().into()
}

/// Why a capture of a page `width` by `height` CSS px in `color_mode`, at `step` when a recording asked for one, wasn't ready
/// within `timeout`, from the page's last `mark`.
pub(super) fn unready(mark: &Mark, width: u32, height: u32, color_mode: ColorMode, step: Option<&Step>, timeout: Duration) -> Unready {
    let seconds = timeout.as_secs();
    if let Some(step) = step.filter(|step| {
        mark.state == "ready" && mark.viewport == viewport(width, height) && mark.color_mode == color_mode.name() && mark.step != step.id
    }) {
        let direction = if step.direction == 1 { "forward" } else { "backward" };
        return Unready(format!(
            "The renderer did not finish painting within {seconds} s (--timeout): it had not painted the playback at \
             progress {} {direction} yet",
            step.progress
        ));
    }
    if mark.state == "ready" && mark.viewport == viewport(width, height) {
        return Unready(format!(
            "The renderer did not finish painting within {seconds} s (--timeout): it had painted in {}, not \
             in {}",
            mark.color_mode,
            color_mode.name()
        ));
    }
    if mark.state == "ready" {
        return Unready(format!(
            "The renderer did not finish painting within {seconds} s (--timeout): it had painted for a {} px page, \
             not this {} px one",
            mark.viewport,
            viewport(width, height)
        ));
    }
    if !mark.waiting.is_empty() {
        return Unready(format!(
            "The renderer did not finish painting within {seconds} s (--timeout) at {} px: {}",
            viewport(width, height),
            mark.waiting
        ));
    }
    Unready(format!(
        "The renderer did not finish painting within {seconds} s (--timeout) at {} px",
        viewport(width, height)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(state: &str, viewport: &str) -> Mark {
        Mark {
            state: state.to_owned(),
            viewport: viewport.to_owned(),
            color_mode: "light".to_owned(),
            ..Mark::default()
        }
    }

    /// Only a mark for the viewport the capture set is ready: one painted for the page before it grew is waited past.
    #[test]
    fn a_page_is_ready_only_at_the_viewport_the_capture_set() {
        assert_eq!(
            readiness(&mark("ready", "1280x4096"), 1280, 4096, ColorMode::Light, None),
            Readiness::Ready
        );
        assert_eq!(
            readiness(&mark("ready", "1280x800"), 1280, 4096, ColorMode::Light, None),
            Readiness::Waiting
        );
        assert_eq!(
            readiness(&mark("ready", ""), 1280, 4096, ColorMode::Light, None),
            Readiness::Waiting
        );
        assert_eq!(readiness(&mark("", ""), 1280, 4096, ColorMode::Light, None), Readiness::Waiting);
    }

    /// After a capture switches the page's color mode in place, a mark from the color mode before is waited past, and a capture
    /// out of time names both.
    #[test]
    fn a_page_is_ready_only_in_the_color_mode_the_capture_switched_to() {
        assert_eq!(
            readiness(&mark("ready", "1280x800"), 1280, 800, ColorMode::Dark, None),
            Readiness::Waiting
        );
        let dark = Mark {
            color_mode: "dark".to_owned(),
            ..mark("ready", "1280x800")
        };
        assert_eq!(readiness(&dark, 1280, 800, ColorMode::Dark, None), Readiness::Ready);
        assert_eq!(
            unready(
                &mark("ready", "1280x800"),
                1280,
                800,
                ColorMode::Dark,
                None,
                Duration::from_secs(60)
            )
            .to_string(),
            "The renderer did not finish painting within 60 s (--timeout): it had painted in light, not in \
             dark, so nothing was saved"
        );
    }

    /// After a recording steps the playback in place, a mark from the sample before is waited past, and a capture out of
    /// time says which sample it waited for.
    #[test]
    fn a_page_is_ready_only_at_the_step_the_recording_asked_for() {
        let step = Step {
            id: "2".to_owned(),
            progress: 0.25,
            direction: -1,
        };
        let before = Mark {
            step: "1".to_owned(),
            ..mark("ready", "1280x800")
        };
        assert_eq!(readiness(&before, 1280, 800, ColorMode::Light, Some(&step)), Readiness::Waiting);
        assert_eq!(readiness(&before, 1280, 800, ColorMode::Light, None), Readiness::Ready);
        let stepped = Mark {
            step: "2".to_owned(),
            ..mark("ready", "1280x800")
        };
        assert_eq!(readiness(&stepped, 1280, 800, ColorMode::Light, Some(&step)), Readiness::Ready);
        assert_eq!(
            unready(&before, 1280, 800, ColorMode::Light, Some(&step), Duration::from_secs(60)).to_string(),
            "The renderer did not finish painting within 60 s (--timeout): it had not painted the playback at progress \
             0.25 backward yet, so nothing was saved"
        );
    }

    /// A failure the page marks with a kind carries it, which a capture branches on rather than the message.
    #[test]
    fn a_failure_the_page_marks_carries_its_kind() {
        let marked = Mark {
            error: "The API renderer has no diff mode; it offers animated".to_owned(),
            failure: MODE_UNAVAILABLE.to_owned(),
            ..mark("failed", "")
        };
        let Readiness::Failed(failed) = readiness(&marked, 1280, 4096, ColorMode::Light, None) else {
            panic!("a failed mark fails the capture");
        };
        assert_eq!(failed.kind, MODE_UNAVAILABLE);
        assert!(super::lacks_mode(&anyhow::Error::from(failed)));
        let unmarked = PageFailed::new("The API renderer has no diff mode; it offers animated".to_owned());
        assert!(
            !super::super::lacks_mode(&anyhow::Error::from(unmarked)),
            "the words alone say nothing"
        );
    }

    /// A failure fails the capture at any viewport, with the page's message or one that says it failed.
    #[test]
    fn a_page_that_failed_fails_the_capture() {
        let failed = Mark {
            error: "The Graph renderer stopped".to_owned(),
            ..mark("failed", "")
        };
        assert_eq!(
            readiness(&failed, 1280, 4096, ColorMode::Light, None),
            Readiness::Failed(PageFailed::new("The Graph renderer stopped".to_owned()))
        );
        assert_eq!(
            readiness(&mark("failed", ""), 1280, 4096, ColorMode::Light, None),
            Readiness::Failed(PageFailed::new(UNEXPLAINED_FAILURE.to_owned()))
        );
    }

    /// Out of time, the capture names the size it waited for, and the size the page was painted for instead.
    #[test]
    fn a_capture_out_of_time_names_the_size_it_waited_for() {
        let timeout = Duration::from_secs(60);
        assert_eq!(
            unready(&mark("ready", "1280x800"), 1280, 4096, ColorMode::Light, None, timeout).to_string(),
            "The renderer did not finish painting within 60 s (--timeout): it had painted for a 1280x800 px page, not \
             this 1280x4096 px one, so nothing was saved"
        );
        assert_eq!(
            unready(&mark("", ""), 1280, 4096, ColorMode::Light, None, timeout).to_string(),
            "The renderer did not finish painting within 60 s (--timeout) at 1280x4096 px, so nothing was saved"
        );
        let resized = Mark {
            waiting: "its renderer last painted its frame at 1276x767 px, and the frame is 1276x4063 px".to_owned(),
            ..mark("", "")
        };
        assert_eq!(
            unready(&resized, 1280, 4096, ColorMode::Light, None, timeout).to_string(),
            "The renderer did not finish painting within 60 s (--timeout) at 1280x4096 px: its renderer last painted its \
             frame at 1276x767 px, and the frame is 1276x4063 px, so nothing was saved"
        );
    }

    /// Past its deadline, a capture's browser timeout is the capture out of time; a page's failure stays a failure, and
    /// an error before the deadline stays as it was.
    #[test]
    fn only_a_capture_past_its_deadline_is_out_of_time() {
        let late = || unready(&mark("", ""), 1280, 4096, ColorMode::Light, None, Duration::from_secs(60));
        let timed_out = || anyhow::anyhow!("The browser did not answer Page.captureScreenshot in time");
        assert!(out_of_time(timed_out(), true, late).downcast_ref::<Unready>().is_some());
        assert!(out_of_time(timed_out(), false, late).downcast_ref::<Unready>().is_none());
        let failed = out_of_time(PageFailed::new("The Graph renderer stopped".to_owned()).into(), true, late);
        assert_eq!(failed.to_string(), "The Graph renderer stopped");
    }

    /// An image saved out of time says what it shows, and what may let it finish.
    #[test]
    fn an_image_saved_out_of_time_says_it_shows_what_was_drawn() {
        let late = unready(&mark("", ""), 1280, 4096, ColorMode::Light, None, Duration::from_secs(600));
        assert_eq!(
            late.best_effort(),
            "The renderer did not finish painting within 600 s (--timeout) at 1280x4096 px, so the image shows only what \
             it had drawn by then; a longer --timeout may let it finish"
        );
        assert_eq!(
            late.kept(),
            "The renderer did not finish painting within 600 s (--timeout) at 1280x4096 px, so the image is the narrower \
             one captured before"
        );
    }
}
