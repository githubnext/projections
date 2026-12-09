//! A capture out of time: the page as it stands, rather than nothing (see `readiness::Unready`).

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, ensure};

use super::{Browser, Capture, browser, hugging, page_state, readiness};

/// How long capturing a page as it stands may take, once its time to paint has run out.
const AS_IT_STANDS: Duration = Duration::from_secs(30);

/// The page captured as it stands, without waiting for it to be ready or for its frames to settle (`paint::settle`,
/// which a renderer still busy laying out never answers): what its renderers had drawn, as the compositor shows it,
/// cropped to its card as a ready one is (`hugging::capture_parameters`). A page that reported a failure meanwhile
/// fails it, as a ready one's capture does.
pub(super) fn as_it_stands(browser: &mut Browser, session: &str, options: &Capture) -> Result<Vec<u8>> {
    let deadline = Instant::now() + AS_IT_STANDS;
    let parameters = hugging::capture_parameters(browser, session, options, deadline)?;
    let shot = browser.call("Page.captureScreenshot", parameters, Some(session), deadline)?;
    let png = browser::base64_decode(shot["data"].as_str().context("No screenshot data")?)?;
    ensure!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "The browser returned no PNG");
    if let readiness::Readiness::Failed(message) =
        readiness::readiness(&page_state(browser, session, deadline)?, options.width, options.height)
    {
        return Err(readiness::PageFailed(message).into());
    }
    Ok(png)
}

/// A card capture that failed with `error`: when it ran out of time (`readiness::Unready`), the page as it stands
/// (`as_it_stands`) and the warning saying so, rather than nothing; otherwise, when it was cancelled, or when even that
/// can't be captured, the error, and nothing is saved.
pub(super) fn instead(browser: &mut Browser, session: &str, options: &Capture, error: anyhow::Error) -> Result<(Vec<u8>, String)> {
    let unready = error
        .downcast_ref::<readiness::Unready>()
        .filter(|_| !options.cancel.load(Ordering::SeqCst));
    let Some(warning) = unready.map(readiness::Unready::best_effort) else {
        return Err(error);
    };
    match as_it_stands(browser, session, options) {
        Ok(png) => Ok((png, warning)),
        Err(late) if late.downcast_ref::<readiness::PageFailed>().is_some() => Err(late),
        Err(late) => Err(anyhow!("{error}; capturing the page as it stood failed too: {late:#}")),
    }
}

/// `error`, from a capture of `options` whose `deadline` may have passed: out of time (`readiness::out_of_time`) once it
/// has, unless the capture was cancelled.
pub(super) fn past(error: anyhow::Error, options: &Capture, deadline: Instant) -> anyhow::Error {
    let past = Instant::now() >= deadline && !options.cancel.load(Ordering::SeqCst);
    readiness::out_of_time(error, past, || {
        readiness::unready(&readiness::Mark::default(), options.width, options.height, options.timeout)
    })
}
