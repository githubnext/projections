//! `projections view screenshot --page`: the viewer's own page, its header, toolbar and summary bar around the
//! projection, captured in a headless browser from the running viewer. The page opens as a capture (`?capture`), so
//! the viewer neither counts it as the person's nor takes its reports; it marks `data-projections-viewer="ready"`
//! once it shows the view settled. It shows the view as a fresh page does: the viewer's projection, pair, mode and
//! selection, not the person's playback position or zoom.

use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};

use super::{Capture, Snapshot, Theme, UNSETTLED, evaluate_string, navigate, open, pause, stable_capture, validate_settings};

/// The viewer page to capture, and how.
pub struct PageRequest {
    /// The viewer page's URL, with its token (and `?viewer=` for a named viewer).
    pub url: String,
    pub theme: Theme,
    pub width: u32,
    pub height: u32,
    pub browser: PathBuf,
    pub timeout: Duration,
}

/// Captures the viewer's page once it shows the view settled.
pub async fn page(request: PageRequest) -> Result<Snapshot> {
    validate_settings(request.width, request.height, 1.0, None, request.timeout)?;
    let separator = if request.url.contains('?') { '&' } else { '?' };
    let options = Capture {
        url: format!("{}{separator}capture", request.url),
        host: None,
        handle: tokio::runtime::Handle::current(),
        browser: request.browser,
        transport: Default::default(),
        sandbox: crate::browser::Sandbox::from_environment(),
        theme: request.theme,
        transparent: false,
        width: request.width,
        height: request.height,
        scale: 1.0,
        zoom: 1.0,
        projection: String::new(),
        hug: false,
        grow: false,
        fit_width: false,
        focusable: false,
        timeout: request.timeout,
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let (png, settled) = tokio::task::spawn_blocking(move || {
        let browsers = crate::browser::Pool::single_use();
        let (mut browser, page) = open(&options, &browsers)?;
        let session = page.session.clone();
        let deadline = Instant::now() + options.timeout;
        let shot = navigate(&mut browser, &session, &options.url, deadline)
            .and_then(|()| wait_ready(&mut browser, &session, &options, deadline))
            .and_then(|()| stable_capture(&mut browser, &session, &options, deadline));
        browsers.give(browser, page)?;
        shot
    })
    .await
    .context("Page capture task failed")??;
    Ok(Snapshot {
        png,
        notices: if settled { Vec::new() } else { vec![UNSETTLED.to_owned()] },
        warnings: Vec::new(),
    })
}

/// Waits until the page says it shows the view settled (`data-projections-viewer`, see the Inspector's `viewerMark`):
/// extracted, and painted by its renderer, which says when it can't.
fn wait_ready(browser: &mut crate::browser::Browser, session: &str, options: &Capture, deadline: Instant) -> Result<()> {
    // The page's last `[mark, renderer, error]`, which a capture that runs out of time names.
    let mut last: [String; 3] = Default::default();
    loop {
        ensure!(Instant::now() < deadline, "{}", unready(&last[0], &last[1], options.timeout));
        let text = match evaluate_string(
            browser,
            session,
            "(({projectionsViewer, projectionsViewerRenderer, projectionsViewerError}) => JSON.stringify([projectionsViewer ?? '', \
             projectionsViewerRenderer ?? '', projectionsViewerError ?? '']))(document.documentElement.dataset)",
            deadline,
        ) {
            Ok(text) => text,
            Err(_) if Instant::now() >= deadline => bail!("{}", unready(&last[0], &last[1], options.timeout)),
            Err(error) => return Err(error),
        };
        last = serde_json::from_str(&text).context("The viewer's page reported its state unreadably")?;
        match last[0].as_str() {
            "ready" => return Ok(()),
            "failed" => bail!("{}; nothing was saved", last[2]),
            _ => pause(&options.cancel, Duration::from_millis(100))?,
        }
    }
}

/// Why the viewer's page wasn't captured: still `mark` (`busy` or `painting`, by `renderer`) after `timeout`.
fn unready(mark: &str, renderer: &str, timeout: Duration) -> String {
    let seconds = timeout.as_secs();
    if mark == "painting" {
        format!("The {renderer} renderer didn't finish drawing the viewer's page within {seconds} s, so nothing was saved")
    } else {
        format!("The viewer's page didn't settle within {seconds} s: it is still extracting, or can't reach the viewer")
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    /// A renderer slow to say it has painted is named when the capture gives up on it, which saves nothing.
    #[test]
    fn a_page_still_painting_names_its_renderer() {
        let timeout = Duration::from_secs(120);
        assert_eq!(
            super::unready("painting", "Graph", timeout),
            "The Graph renderer didn't finish drawing the viewer's page within 120 s, so nothing was saved"
        );
        assert!(super::unready("busy", "", timeout).contains("still extracting"));
    }
}
