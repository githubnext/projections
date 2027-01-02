//! More than one color mode from one layout: a snapshot asked for in another color mode too (`Capture::also`) is drawn again in
//! it on the page that was laid out, sized and captured in the first, rather than opened again from scratch. The page
//! switches its color mode in place (`switch`, the snapshot page's `snapshotColorModeEvent`): its renderers are sent the new
//! color mode as an environment, not a new document, so they keep their layout and only repaint, and the page marks itself
//! ready again in the new color mode (`readiness::Mark::color_mode`), at the size it has. A renderer frame that marks the color mode it
//! has handled (the SDK's `data-handled-color-mode` on its root) is waited for until it has handled the new one
//! (`applied`), before its frames are settled and captured as any capture's are.
//!
//! Fitting a card can capture it more than once before it knows which capture is the image, and measures the page and
//! opens it again at other sizes after each. So each capture is drawn in its other color modes as soon as it is captured
//! (`captured`), then switched back, and is ready again in the first before anything measures it, as a snapshot drawn
//! in that color mode alone is measured; the image's other color modes are those of its capture (`others`). That time is the
//! other color modes' own: each capture in them has its own `--timeout`, and a fit's time leaves it out (`Capture::lent`).

use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::json;

use super::{
    Browser, Capture, ColorMode, Request, Snapshot, UNSETTLED, browser, card, hugging, late, open, paint, prepare, readiness,
    stable_capture, wait_ready,
};

/// The snapshot page's event that switches its color mode in place (the page's `snapshotColorModeEvent`).
const COLOR_MODE_EVENT: &str = "projections-snapshot-color-mode";

/// One of a capture's other color modes: its PNG, whether two consecutive captures matched, and why it is not a complete
/// capture when it isn't.
#[derive(Clone)]
pub(super) struct Shot {
    pub png: Vec<u8>,
    pub settled: bool,
    pub incomplete: Option<String>,
}

/// A capture in the first color mode and the same page captured in each other color mode (`Capture::also`), in their order.
pub(super) struct Redrawn {
    primary: Vec<u8>,
    others: Vec<Shot>,
}

/// Sets what the page's media queries see: its colour scheme, and reduced motion. Best effort, as older browsers may
/// lack it; the page applies the color mode itself.
pub(super) fn emulate_media(browser: &mut Browser, session: &str, color_mode: ColorMode, deadline: Instant) {
    let _ = browser.call(
        "Emulation.setEmulatedMedia",
        json!({"media": "screen", "features": [
            {"name": "prefers-color-scheme", "value": color_mode.name()},
            {"name": "prefers-reduced-motion", "value": "reduce"},
        ]}),
        Some(session),
        deadline,
    );
}

/// Switches the page to `color_mode` in place (see the module), failing when the page can't.
fn switch(browser: &mut Browser, session: &str, color_mode: ColorMode, deadline: Instant) -> Result<()> {
    emulate_media(browser, session, color_mode, deadline);
    // `dispatchEvent` is false when the page cancelled the event, which it does to say it switches.
    let dispatched = browser.call(
        "Runtime.evaluate",
        json!({
            "expression": format!(
                "dispatchEvent(new CustomEvent('{COLOR_MODE_EVENT}', {{detail: '{}', cancelable: true}}))",
                color_mode.name()
            ),
            "returnByValue": true,
        }),
        Some(session),
        deadline,
    )?;
    if dispatched["result"]["value"] != json!(false) {
        bail!("The snapshot page cannot switch to the {} color mode in place", color_mode.name());
    }
    Ok(())
}

/// The page captured in `color_mode` as it is laid out now, once it is ready in it (`wait_ready`, `stable_capture`), within
/// the capture's time; out of time, as it stands (`late::instead`), marked incomplete.
fn capture_in(browser: &mut Browser, session: &str, options: &mut Capture, color_mode: ColorMode) -> Result<Shot> {
    let primary = std::mem::replace(&mut options.color_mode, color_mode);
    let deadline = Instant::now() + options.timeout;
    let captured = switch(browser, session, color_mode, deadline)
        .and_then(|()| ready_in(browser, session, options, deadline))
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
    options.color_mode = primary;
    shot
}

/// Waits until the page is ready in `options.color_mode` (`wait_ready`) and each renderer frame on its viewport that marks
/// the color mode it applied has applied it (`applied`).
fn ready_in(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<()> {
    wait_ready(browser, session, options, deadline)?;
    applied(browser, session, options.color_mode, deadline)
}

/// The script that waits until a renderer frame shows `color_mode`'s mark (`data-handled-color-mode` on its root, which the
/// SDK sets once the renderer's handlers have handled an environment), or has none: a renderer built with an SDK from
/// before it isn't waited for.
fn applying(color_mode: ColorMode) -> String {
    format!(
        "new Promise(resolve => {{ \
           const root = document.documentElement; \
           const shown = () => !root.dataset.handledColorMode || root.dataset.handledColorMode === '{}'; \
           if (shown()) return resolve(true); \
           const observer = new MutationObserver(() => {{ if (shown()) {{ observer.disconnect(); resolve(true); }} }}); \
           observer.observe(root, {{attributes: true, attributeFilter: ['data-handled-color-mode']}}); \
         }})",
        color_mode.name()
    )
}

/// Waits until each renderer frame on the page's viewport has applied `color_mode` (`applying`): the page says it is ready
/// once its renderers have been sent the color mode, which a renderer applies as it handles it, so a capture settled before
/// then could show its drawing in the color mode before. A frame off the viewport, or nested in another renderer's, isn't
/// waited for, nor is one that goes away meanwhile.
fn applied(browser: &mut Browser, session: &str, color_mode: ColorMode, deadline: Instant) -> Result<()> {
    for target in paint::frames(browser, session, deadline)? {
        if paint::on_viewport(browser, session, &target, deadline) != Some(true) {
            continue;
        }
        let Ok(attached) = browser.call(
            "Target.attachToTarget",
            json!({"targetId": target, "flatten": true}),
            None,
            deadline,
        ) else {
            continue;
        };
        let Some(frame) = attached["sessionId"].as_str().map(str::to_owned) else {
            continue;
        };
        let shown = browser.call(
            "Runtime.evaluate",
            json!({"expression": applying(color_mode), "awaitPromise": true, "returnByValue": true}),
            Some(&frame),
            deadline,
        );
        let _ = browser.call("Target.detachFromTarget", json!({"sessionId": frame}), None, deadline);
        if shown.is_err() && Instant::now() >= deadline {
            return shown.map(|_| ());
        }
    }
    Ok(())
}

/// The page captured in each other color mode (`Capture::also`) as it is laid out now, then, to `restore` it for what
/// measures or captures it next, switched back to the first and ready in it again (`ready_in`); the time it took is lent
/// (`Capture::lent`).
fn capture_others(browser: &mut Browser, session: &str, options: &mut Capture, restore: bool) -> Result<Vec<Shot>> {
    let started = Instant::now();
    let mut captured = || -> Result<Vec<Shot>> {
        let mut others = Vec::with_capacity(options.also.len());
        for color_mode in options.also.clone() {
            others.push(capture_in(browser, session, options, color_mode)?);
        }
        if !restore {
            return Ok(others);
        }
        let deadline = Instant::now() + options.timeout;
        switch(browser, session, options.color_mode, deadline)?;
        // Ready again in the first, or the snapshot fails, never saving a capture as it stands (`late::instead`) that may
        // still show another color mode, nor measuring the page in it.
        ready_in(browser, session, options, deadline).map_err(|error| {
            readiness::PageFailed::new(format!(
                "The snapshot page was not drawn in the {} color mode again after its other color modes: {error:#}",
                options.color_mode.name()
            ))
        })?;
        Ok(others)
    };
    let others = captured();
    options.lent += started.elapsed();
    others
}

/// Switches the page to `color_mode` in place for what is drawn next, as a recording draws its playback again in each other
/// color mode (`recording`): `options.color_mode` becomes it, and the page is ready in it (`ready_in`) within the capture's time.
pub(super) fn redraw_in(browser: &mut Browser, session: &str, options: &mut Capture, color_mode: ColorMode) -> Result<()> {
    options.color_mode = color_mode;
    let deadline = Instant::now() + options.timeout;
    switch(browser, session, color_mode, deadline)
        .and_then(|()| ready_in(browser, session, options, deadline))
        .map_err(|error| late::past(error, options, deadline))
}

/// Draws the capture the page was just captured as, `png` in the first color mode, in its other color modes (`Capture::also`),
/// on the page as it stands (see the module).
pub(super) fn captured(browser: &mut Browser, session: &str, options: &mut Capture, png: &[u8]) -> Result<()> {
    if options.also.is_empty() || options.redrawn.iter().any(|redrawn| redrawn.primary == png) {
        return Ok(());
    }
    let others = capture_others(browser, session, options, true)?;
    options.redrawn.push(Redrawn {
        primary: png.to_vec(),
        others,
    });
    Ok(())
}

/// The other color modes of the image `png` the card was captured as: those of its capture (`captured`). An image that is
/// not a complete capture (`incomplete`) has them from the page as it stands, each as incomplete, and the page is left
/// in the last of them: nothing measures it after.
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
        let mut others = capture_others(browser, session, options, false)?;
        for shot in &mut others {
            shot.incomplete.get_or_insert_with(|| reason.to_owned());
        }
        return Ok(others);
    }
    match options.redrawn.iter().find(|redrawn| redrawn.primary == png) {
        Some(redrawn) => Ok(redrawn.others.clone()),
        None => bail!("The image was not drawn in its other color modes when it was captured"),
    }
}

/// Renders as [`render_with`] does, in the request's color mode and then in each of `also`, from the one layout: the page is
/// opened, laid out and sized once, in the request's color mode, and drawn again in each other color mode as it is (see `color_modes`).
/// One snapshot for each color mode, the request's first; every one has the same size, notices and warnings, apart from
/// whether it settled and whether it is complete.
pub async fn render_color_modes(request: Request, also: &[ColorMode], browsers: &browser::Pool) -> Result<Vec<Snapshot>> {
    let hug = super::size::hugs(request.frame, request.fitted);
    let mut prepared = prepare(request).await?;
    let host = prepared.host;
    let notices = std::mem::take(&mut prepared.notices);
    let mut options = prepared.capture;
    options.also = also
        .iter()
        .copied()
        .filter(|color_mode| *color_mode != options.color_mode)
        .collect();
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
