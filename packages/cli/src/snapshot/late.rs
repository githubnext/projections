//! A capture out of time: the page as it stands, rather than nothing (see `readiness::Unready`).

use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};

use super::{Browser, Capture, browser, hugging, paint};

/// How long capturing a page as it stands may take, once its time to paint has run out.
const AS_IT_STANDS: Duration = Duration::from_secs(30);

/// How long, of `AS_IT_STANDS`, its frames may take to show what they painted (`paint::settle`): a renderer still busy
/// laying out runs no frames, so it is captured without.
const AS_IT_STANDS_SETTLING: Duration = Duration::from_secs(10);

/// The page captured as it stands, without waiting for it to be ready: its frames showing what they painted, as far as
/// they do within `AS_IT_STANDS_SETTLING`, cropped to its card as a ready one is (`hugging::capture_parameters`). What a
/// renderer out of time had drawn.
pub(super) fn as_it_stands(browser: &mut Browser, session: &str, options: &Capture) -> Result<Vec<u8>> {
    let deadline = Instant::now() + AS_IT_STANDS;
    // Unsettled, the frames show what they had shown before: still a picture of the page.
    let _ = paint::settle(browser, session, Instant::now() + AS_IT_STANDS_SETTLING);
    let parameters = hugging::capture_parameters(browser, session, options, deadline)?;
    let shot = browser.call("Page.captureScreenshot", parameters, Some(session), deadline)?;
    let png = browser::base64_decode(shot["data"].as_str().context("No screenshot data")?)?;
    ensure!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "The browser returned no PNG");
    Ok(png)
}
