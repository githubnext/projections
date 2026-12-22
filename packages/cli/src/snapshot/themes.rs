//! More than one theme from one layout: a snapshot asked for in another theme too (`Capture::also`) is drawn again in
//! it on the page that was laid out, sized and captured in the first, rather than opened again from scratch. The page
//! switches its theme in place (`switch`, the snapshot page's `snapshotThemeEvent`): its renderers are sent the new
//! theme as an environment, not a new document, so they keep their layout and only repaint, and the page marks itself
//! ready again in the new theme (`readiness::Mark::theme`), at the size it has. A renderer frame that marks the theme it
//! has handled (the SDK's `data-handled-color-mode` on its root) is waited for until it has handled the new one
//! (`applied`), before its frames are settled and captured as any capture's are.
//!
//! Fitting a card can capture it more than once before it knows which capture is the image, and measures the page and
//! opens it again at other sizes after each. So each capture is drawn in its other themes as soon as it is captured
//! (`captured`), then switched back, and is ready again in the first before anything measures it, as a snapshot drawn
//! in that theme alone is measured; the image's other themes are those of its capture (`others`). That time is the
//! other themes' own: each capture in them has its own `--timeout`, and a fit's time leaves it out (`Capture::lent`).

use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::json;

use super::{
    Browser, Capture, Request, Snapshot, Theme, UNSETTLED, browser, card, hugging, late, open, paint, prepare, readiness, stable_capture,
    wait_ready,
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
    options.theme = primary;
    shot
}

/// Waits until the page is ready in `options.theme` (`wait_ready`) and each renderer frame on its viewport that marks
/// the theme it applied has applied it (`applied`).
fn ready_in(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<()> {
    wait_ready(browser, session, options, deadline)?;
    applied(browser, session, options.theme, deadline)
}

/// The script that waits until a renderer frame shows `theme`'s mark (`data-handled-color-mode` on its root, which the
/// SDK sets once the renderer's handlers have handled an environment), or has none: a renderer built with an SDK from
/// before it isn't waited for.
fn applying(theme: Theme) -> String {
    format!(
        "new Promise(resolve => {{ \
           const root = document.documentElement; \
           const shown = () => !root.dataset.handledColorMode || root.dataset.handledColorMode === '{}'; \
           if (shown()) return resolve(true); \
           const observer = new MutationObserver(() => {{ if (shown()) {{ observer.disconnect(); resolve(true); }} }}); \
           observer.observe(root, {{attributes: true, attributeFilter: ['data-handled-color-mode']}}); \
         }})",
        theme.name()
    )
}

/// Waits until each renderer frame on the page's viewport has applied `theme` (`applying`): the page says it is ready
/// once its renderers have been sent the theme, which a renderer applies as it handles it, so a capture settled before
/// then could show its drawing in the theme before. A frame off the viewport, or nested in another renderer's, isn't
/// waited for, nor is one that goes away meanwhile.
fn applied(browser: &mut Browser, session: &str, theme: Theme, deadline: Instant) -> Result<()> {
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
            json!({"expression": applying(theme), "awaitPromise": true, "returnByValue": true}),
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

/// The page captured in each other theme (`Capture::also`) as it is laid out now, then, to `restore` it for what
/// measures or captures it next, switched back to the first and ready in it again (`ready_in`); the time it took is lent
/// (`Capture::lent`).
fn capture_others(browser: &mut Browser, session: &str, options: &mut Capture, restore: bool) -> Result<Vec<Shot>> {
    let started = Instant::now();
    let mut captured = || -> Result<Vec<Shot>> {
        let mut others = Vec::with_capacity(options.also.len());
        for theme in options.also.clone() {
            others.push(capture_in(browser, session, options, theme)?);
        }
        if !restore {
            return Ok(others);
        }
        let deadline = Instant::now() + options.timeout;
        switch(browser, session, options.theme, deadline)?;
        // Ready again in the first, or the snapshot fails, never saving a capture as it stands (`late::instead`) that may
        // still show another theme, nor measuring the page in it.
        ready_in(browser, session, options, deadline).map_err(|error| {
            readiness::PageFailed(format!(
                "The snapshot page was not drawn in the {} theme again after its other themes: {error:#}",
                options.theme.name()
            ))
        })?;
        Ok(others)
    };
    let others = captured();
    options.lent += started.elapsed();
    others
}

/// Switches the page to `theme` in place for what is drawn next, as a recording draws its playback again in each other
/// theme (`recording`): `options.theme` becomes it, and the page is ready in it (`ready_in`) within the capture's time.
pub(super) fn redraw_in(browser: &mut Browser, session: &str, options: &mut Capture, theme: Theme) -> Result<()> {
    options.theme = theme;
    let deadline = Instant::now() + options.timeout;
    switch(browser, session, theme, deadline)
        .and_then(|()| ready_in(browser, session, options, deadline))
        .map_err(|error| late::past(error, options, deadline))
}

/// Draws the capture the page was just captured as, `png` in the first theme, in its other themes (`Capture::also`),
/// on the page as it stands (see the module).
pub(super) fn captured(browser: &mut Browser, session: &str, options: &mut Capture, png: &[u8]) -> Result<()> {
    if options.also.is_empty() || options.themed.iter().any(|themed| themed.primary == png) {
        return Ok(());
    }
    let others = capture_others(browser, session, options, true)?;
    options.themed.push(Themed {
        primary: png.to_vec(),
        others,
    });
    Ok(())
}

/// The other themes of the image `png` the card was captured as: those of its capture (`captured`). An image that is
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
    match options.themed.iter().find(|themed| themed.primary == png) {
        Some(themed) => Ok(themed.others.clone()),
        None => bail!("The image was not drawn in its other themes when it was captured"),
    }
}

/// Renders as [`render_with`] does, in the request's theme and then in each of `also`, from the one layout: the page is
/// opened, laid out and sized once, in the request's theme, and drawn again in each other theme as it is (see `themes`).
/// One snapshot for each theme, the request's first; every one has the same size, notices and warnings, apart from
/// whether it settled and whether it is complete.
pub async fn render_themes(request: Request, also: &[Theme], browsers: &browser::Pool) -> Result<Vec<Snapshot>> {
    let hug = super::size::hugs(request.frame, request.fitted);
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
