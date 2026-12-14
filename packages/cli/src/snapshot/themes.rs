//! More than one theme from one layout: a snapshot asked for in another theme too (`Capture::also`) is drawn again in
//! it on the page that was laid out, sized and captured in the first, rather than opened again from scratch. The page
//! switches its theme in place (`switch`, the snapshot page's `snapshotThemeEvent`): its renderers are sent the new
//! theme as an environment, not a new document, so they keep their layout and only repaint, and the page marks itself
//! ready again in the new theme (`readiness::Mark::theme`), at the size it has.
//!
//! Fitting a card to its content (`card::shoot`) can capture it more than once, and measures the page after a capture,
//! opening it again at other sizes, before it knows which capture is the image. So the other themes of a capture are
//! taken just before the page next changes (`before_change`, from `hugging::resize` and `hugging::open`), when the
//! capture may still be the image, or at the end on the page as it stands (`others`); measuring in between reads the
//! page in the first theme, as a snapshot drawn in that theme alone does.

use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::json;

use super::{
    Browser, Capture, Frame, Request, Snapshot, Theme, UNSETTLED, browser, card, hugging, late, open, prepare, stable_capture, wait_ready,
};

/// The snapshot page's event that switches its theme in place (the page's `snapshotThemeEvent`).
const THEME_EVENT: &str = "projections-snapshot-theme";

/// One of a capture's other themes: its PNG, whether two consecutive captures matched, and why it is not a complete
/// capture when it isn't.
#[derive(Clone)]
pub(super) struct Shot {
    pub png: Vec<u8>,
    pub settled: bool,
    pub incomplete: Option<String>,
}

/// A capture in the first theme and the same page captured in each other theme (`Capture::also`), in their order.
pub(super) struct Themed {
    primary: Vec<u8>,
    others: Vec<Shot>,
}

/// A capture in the first theme whose other themes aren't captured yet, with the page's size and zoom it was captured
/// at: the fit sets the next ones in `Capture` before it resizes the page (`before_change`).
pub(super) struct Pending {
    png: Vec<u8>,
    width: u32,
    height: u32,
    zoom: f64,
}

impl Pending {
    /// Puts its size and zoom in `options`, returning the ones there were.
    fn swap(&mut self, options: &mut Capture) {
        std::mem::swap(&mut self.width, &mut options.width);
        std::mem::swap(&mut self.height, &mut options.height);
        std::mem::swap(&mut self.zoom, &mut options.zoom);
    }
}

/// Sets what the page's media queries see: its colour scheme, and reduced motion. Best effort, as older browsers may
/// lack it; the page applies the theme itself.
pub(super) fn emulate_media(browser: &mut Browser, session: &str, theme: Theme, deadline: Instant) {
    let _ = browser.call(
        "Emulation.setEmulatedMedia",
        json!({"media": "screen", "features": [
            {"name": "prefers-color-scheme", "value": theme.name()},
            {"name": "prefers-reduced-motion", "value": "reduce"},
        ]}),
        Some(session),
        deadline,
    );
}

/// Switches the page to `theme` in place (see the module), failing when the page can't.
fn switch(browser: &mut Browser, session: &str, theme: Theme, deadline: Instant) -> Result<()> {
    emulate_media(browser, session, theme, deadline);
    // `dispatchEvent` is false when the page cancelled the event, which it does to say it switches.
    let dispatched = browser.call(
        "Runtime.evaluate",
        json!({
            "expression": format!(
                "dispatchEvent(new CustomEvent('{THEME_EVENT}', {{detail: '{}', cancelable: true}}))",
                theme.name()
            ),
            "returnByValue": true,
        }),
        Some(session),
        deadline,
    )?;
    if dispatched["result"]["value"] != json!(false) {
        bail!("The snapshot page cannot switch to the {} theme in place", theme.name());
    }
    Ok(())
}

/// The page captured in `theme` as it is laid out now, once it is ready in it (`wait_ready`, `stable_capture`), within
/// the capture's time; out of time, as it stands (`late::instead`), marked incomplete.
fn capture_in(browser: &mut Browser, session: &str, options: &mut Capture, theme: Theme) -> Result<Shot> {
    let primary = std::mem::replace(&mut options.theme, theme);
    let deadline = Instant::now() + options.timeout;
    let captured = switch(browser, session, theme, deadline)
        .and_then(|()| wait_ready(browser, session, options, deadline))
        .and_then(|()| stable_capture(browser, session, options, deadline))
        .map_err(|error| late::past(error, options, deadline));
    let shot = match captured {
        Ok((png, settled)) => Ok(Shot {
            png,
            settled,
            incomplete: None,
        }),
        Err(error) => late::instead(browser, session, options, error).map(|(png, reason)| Shot {
            png,
            settled: true,
            incomplete: Some(reason),
        }),
    };
    options.theme = primary;
    shot
}

/// The page captured in each other theme (`Capture::also`) as it is laid out now, at the size and zoom it was captured
/// at in the first (`pending`'s), then switched back to the first, which the page is next measured or captured in
/// (without waiting for it to repaint: whatever reads it next waits for it to be ready in that theme).
fn capture_others(browser: &mut Browser, session: &str, options: &mut Capture, pending: &mut Pending) -> Result<Vec<Shot>> {
    pending.swap(options);
    let mut captured = || -> Result<Vec<Shot>> {
        let mut others = Vec::with_capacity(options.also.len());
        for theme in options.also.clone() {
            others.push(capture_in(browser, session, options, theme)?);
        }
        switch(browser, session, options.theme, Instant::now() + options.timeout)?;
        Ok(others)
    };
    let others = captured();
    pending.swap(options);
    others
}

/// The page as it stands now, as a pending capture of `png`.
fn now(options: &Capture, png: &[u8]) -> Pending {
    Pending {
        png: png.to_vec(),
        width: options.width,
        height: options.height,
        zoom: options.zoom,
    }
}

/// Says the page was just captured in the first theme as `png`: its other themes are captured before the page changes
/// (`before_change`) or at the end (`others`).
pub(super) fn captured(options: &mut Capture, png: &[u8]) {
    if !options.also.is_empty() {
        options.pending = Some(now(options, png));
    }
}

/// Before the page changes (it is resized or opened again): captures the other themes of the capture it was last
/// captured as, when that has none yet.
pub(super) fn before_change(browser: &mut Browser, session: &str, options: &mut Capture) -> Result<()> {
    let Some(mut pending) = options.pending.take() else {
        return Ok(());
    };
    if options.themed.iter().any(|themed| themed.primary == pending.png) {
        return Ok(());
    }
    let others = capture_others(browser, session, options, &mut pending)?;
    options.themed.push(Themed {
        primary: pending.png,
        others,
    });
    Ok(())
}

/// The other themes of the image `png` the card was captured as: those taken before the page changed, or on the page as
/// it stands when it is still as captured. An image that is not a complete capture (`incomplete`) has them from the page
/// as it stands, each as incomplete.
pub(super) fn others(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    png: &[u8],
    incomplete: Option<&str>,
) -> Result<Vec<Shot>> {
    if options.also.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(reason) = incomplete {
        let mut others = capture_others(browser, session, options, &mut now(options, png))?;
        for shot in &mut others {
            shot.incomplete.get_or_insert_with(|| reason.to_owned());
        }
        return Ok(others);
    }
    if let Some(themed) = options.themed.iter().find(|themed| themed.primary == png) {
        return Ok(themed.others.clone());
    }
    if let Some(mut pending) = options.pending.take_if(|pending| pending.png == png) {
        return capture_others(browser, session, options, &mut pending);
    }
    bail!("The image's page changed before it was drawn in its other themes")
}

/// Renders as [`render_with`] does, in the request's theme and then in each of `also`, from the one layout: the page is
/// opened, laid out and sized once, in the request's theme, and drawn again in each other theme as it is (see `themes`).
/// One snapshot for each theme, the request's first; every one has the same size, notices and warnings, apart from
/// whether it settled and whether it is complete.
pub async fn render_themes(request: Request, also: &[Theme], browsers: &browser::Pool) -> Result<Vec<Snapshot>> {
    let hug = request.frame == Frame::Card;
    let mut prepared = prepare(request).await?;
    let host = prepared.host;
    let notices = std::mem::take(&mut prepared.notices);
    let mut options = prepared.capture;
    options.also = also.iter().copied().filter(|theme| *theme != options.theme).collect();
    hugging::hug(&mut options, hug);
    let browsers = browsers.clone();
    let captured = tokio::task::spawn_blocking(move || {
        let (mut browser, page) = open(&options, &browsers)?;
        let shot = card::shoot(&mut browser, &page.session, &mut options).and_then(|card| {
            let others = others(&mut browser, &page.session, &mut options, &card.png, card.incomplete.as_deref())?;
            Ok((card, others))
        });
        browsers.give(browser, page)?;
        shot
    })
    .await;
    host.close().await;
    let (card, others) = captured.context("Snapshot capture task failed")??;
    let mut shared = notices;
    shared.extend(card.cropped);
    let snapshot = |png: Vec<u8>, settled: bool, incomplete: Option<String>| {
        let mut notices = shared.clone();
        if !settled {
            notices.push(UNSETTLED.to_owned());
        }
        Snapshot {
            png,
            notices,
            warnings: card.warnings.clone(),
            incomplete,
        }
    };
    let first = snapshot(card.png.clone(), card.settled, card.incomplete.clone());
    Ok(std::iter::once(first)
        .chain(others.into_iter().map(|shot| snapshot(shot.png, shot.settled, shot.incomplete)))
        .collect())
}
