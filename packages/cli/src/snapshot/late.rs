//! A capture out of time: the page as it stands, rather than nothing (see `readiness::Unready`).

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, ensure};
use serde_json::Value;

use super::{Browser, Capture, browser, fitting, hugging, page_state, readiness};

/// The default time to paint `document`: a minute, and a second more for every
/// five entities it holds (both sides of a comparison), at most ten minutes.
pub fn paint_timeout(document: &Value) -> Duration {
    let count = |extraction: &Value| extraction["entities"].as_array().map_or(0, Vec::len) as u64;
    let entities = if document["format"] == "projections.comparison" {
        count(&document["before"]["extraction"]) + count(&document["after"]["extraction"])
    } else {
        count(&document["extraction"])
    };
    Duration::from_secs((60 + entities / 5).min(600))
}

/// How long capturing a page as it stands may take, once its time to paint has run out.
const AS_IT_STANDS: Duration = Duration::from_secs(30);

/// The page captured as it stands, without waiting for it to be ready or for its frames to settle (`paint::settle`,
/// which a renderer still busy laying out never answers): what its renderers had drawn, as the compositor shows it,
/// cropped to its card as a ready one is (`hugging::capture_parameters`), and no larger than the image may be
/// (`fitting::as_it_stands`). A page that reported a failure meanwhile
/// fails it, as a ready one's capture does.
pub(super) fn as_it_stands(browser: &mut Browser, session: &str, options: &mut Capture) -> Result<Vec<u8>> {
    let deadline = Instant::now() + AS_IT_STANDS;
    fitting::as_it_stands(browser, session, options, deadline)?;
    let parameters = hugging::capture_parameters(browser, session, options, deadline)?;
    let shot = browser.call("Page.captureScreenshot", parameters, Some(session), deadline)?;
    let png = browser::base64_decode(shot["data"].as_str().context("No screenshot data")?)?;
    ensure!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "The browser returned no PNG");
    if let readiness::Readiness::Failed(message) = readiness::readiness(
        &page_state(browser, session, deadline)?,
        options.width,
        options.height,
        options.color_mode,
        options.step.as_ref(),
    ) {
        return Err(readiness::PageFailed(message).into());
    }
    Ok(png)
}

/// A card capture that failed with `error`: when it ran out of time (`readiness::Unready`), the page as it stands
/// (`as_it_stands`) and the warning saying so, rather than nothing; otherwise, when it was cancelled, or when even that
/// can't be captured, the error, and nothing is saved.
pub(super) fn instead(browser: &mut Browser, session: &str, options: &mut Capture, error: anyhow::Error) -> Result<(Vec<u8>, String)> {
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
        readiness::unready(
            &readiness::Mark::default(),
            options.width,
            options.height,
            options.color_mode,
            options.step.as_ref(),
            options.timeout,
        )
    })
}

/// What a widening (`width::fit`) that failed with `error` leaves: when it ran out of time (`readiness::Unready`), the
/// narrower image already `captured`, with its own warning (`drawn`, not the one the wider capture would have had) and
/// one saying it is the one kept; cancelled, or failing otherwise, the error, and nothing is saved.
pub(super) fn narrower<T>(error: anyhow::Error, cancelled: bool, captured: T, drawn: Option<String>) -> Result<(T, Vec<String>)> {
    let unready = error.downcast_ref::<readiness::Unready>().filter(|_| !cancelled);
    let Some(kept) = unready.map(readiness::Unready::kept) else {
        return Err(error);
    };
    Ok((captured, drawn.into_iter().chain([kept]).collect()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A widening out of time, its resize past the deadline included, keeps the narrower image with its own warning and
    /// one saying it was kept; cancelled, or with the page failed, it saves nothing.
    #[test]
    fn a_widening_out_of_time_keeps_the_narrower_image() {
        let late = || {
            readiness::unready(
                &readiness::Mark::default(),
                2560,
                800,
                super::super::ColorMode::Light,
                None,
                Duration::from_secs(60),
            )
        };
        let resize_late = || {
            readiness::out_of_time(
                anyhow::anyhow!("The browser did not answer Emulation.setDeviceMetricsOverride in time"),
                true,
                late,
            )
        };
        let (image, warnings) = narrower(resize_late(), false, "narrow", Some("drawn small".to_owned())).unwrap();
        assert_eq!(image, "narrow");
        assert_eq!(warnings[0], "drawn small");
        assert!(
            warnings[1].ends_with("so the image is the narrower one captured before"),
            "{warnings:?}"
        );
        assert!(narrower(resize_late(), true, "narrow", None).is_err());
        let failed = readiness::PageFailed("The Graph renderer stopped".to_owned());
        assert!(narrower(failed.into(), false, "narrow", None).is_err());
    }
}
