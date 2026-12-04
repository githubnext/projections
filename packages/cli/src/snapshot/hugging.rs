//! A card frame that hugs the renderer's content: the page sizes the card to it (`hug=1`) and the capture is cropped
//! to the card, at most the viewport. Content taller than the viewport grows it first, up to the tallest snapshot, when
//! the request lets it (`grow`); otherwise the image cuts the content off, and says so. `--frames` keeps every frame
//! the viewport's size. A page drawn smaller to fit the image's width (`Capture::zoom`, see `width`) grows to what the
//! image's height allows at that size.

use std::time::Instant;

use anyhow::Result;
use serde_json::{Value, json};

use super::{Browser, Capture, MAX_PIXELS, evaluate_string, wait_ready};

/// The tallest viewport a card grows to, in CSS pixels: what `--height` allows, and at most `MAX_PIXELS` device pixels.
pub(super) fn tallest(scale: f64) -> u32 {
    ((MAX_PIXELS / scale).floor() as u32).min(4096)
}

/// The tallest page a card grows to, in CSS pixels: `tallest`, more when the page is drawn smaller (`Capture::zoom`),
/// so the image is at most `tallest`, and at most `rendererLimits.maxHeight`, the tallest frame a renderer asks for.
fn tallest_page(options: &Capture) -> u32 {
    ((f64::from(tallest(options.scale)) / options.zoom).floor() as u32).min(20_000)
}

/// Sizes the page to `options`: its width and height, drawn at the image's density times its zoom.
pub(super) fn resize(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<()> {
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({
            "width": options.width, "height": options.height,
            "deviceScaleFactor": options.scale * options.zoom, "mobile": false,
            "screenWidth": options.width, "screenHeight": options.height,
        }),
        Some(session),
        deadline,
    )?;
    Ok(())
}

/// Waits for the page to lay itself out at its new size, in its next frames, and to be ready again.
pub(super) fn settle(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<()> {
    browser.call(
        "Runtime.evaluate",
        json!({
            "expression": "new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
            "awaitPromise": true,
            "returnByValue": true,
        }),
        Some(session),
        deadline,
    )?;
    wait_ready(browser, session, options, deadline)
}

/// How many CSS pixels more the renderer asks for than the page gives its stage: the page marks the height a hugging
/// card's stage asks for (`data-requested-height`), and a viewport too short for it shrinks the stage below that.
fn shortfall(browser: &mut Browser, session: &str, deadline: Instant) -> Result<f64> {
    let text = evaluate_string(
        browser,
        session,
        "(() => { const stage = document.querySelector('#snapshot [data-requested-height]'); \
         return stage ? String(Number(stage.dataset.requestedHeight) - stage.getBoundingClientRect().height) : '' })()",
        deadline,
    )?;
    Ok(text.parse::<f64>().ok().filter(|short| short.is_finite()).unwrap_or(0.0))
}

/// Gives a hugging card the height its content asks for: grows the viewport to it when `options.grow` (at most
/// `tallest`), then returns a notice when the image still cuts the content off and no height could fit it.
pub(super) fn fit(browser: &mut Browser, session: &str, options: &mut Capture, deadline: Instant) -> Result<Option<String>> {
    if !options.hug {
        return Ok(None);
    }
    let most = if options.grow { tallest_page(options) } else { options.height };
    // A renderer can ask again once its stage grows, so a few rounds.
    for _ in 0..3 {
        let short = shortfall(browser, session, deadline)?;
        if short < 1.0 || options.height >= most {
            break;
        }
        options.height = (options.height + short.ceil() as u32).min(most);
        resize(browser, session, options, deadline)?;
        settle(browser, session, options, deadline)?;
    }
    let short = shortfall(browser, session, deadline)?;
    let needed = options.height + short.ceil() as u32;
    let tallest_page = tallest_page(options);
    // An explicit height is the most the image is, which a renderer fitted to its stage only draws smaller in.
    if short < 1.0 || !(options.grow || needed > tallest_page) {
        return Ok(None);
    }
    // In the image's pixels, which a page drawn smaller (`Capture::zoom`) has fewer of than its own.
    let image = |page: u32| (f64::from(page) * options.zoom).round() as u32;
    let limit = if needed > tallest_page {
        format!(
            "the tallest snapshot, {} px at this --scale; --focus changes or --entity ID opens on less of it",
            tallest(options.scale)
        )
    } else {
        format!("the {} px it grew to", image(options.height))
    };
    Ok(Some(format!(
        "The image cuts the renderer's content off or draws it smaller: it asked for {} px of height, more than {limit}",
        image(needed)
    )))
}

/// Asks the page for a hugging card, when `hug`.
pub(super) fn hug(options: &mut Capture, hug: bool) {
    if hug {
        options.url += "&hug=1";
        options.hug = true;
    }
}

/// The screenshot's parameters: the whole viewport, or for a hugging card its height from the top (with the pixel of
/// room below its edge that the page keeps), at most the viewport's.
pub(super) fn capture_parameters(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<Value> {
    let mut parameters = json!({"format": "png", "fromSurface": true, "captureBeyondViewport": false});
    if !options.hug {
        return Ok(parameters);
    }
    let bottom = evaluate_string(
        browser,
        session,
        "String(document.querySelector('#snapshot .pi-snapshot-card')?.getBoundingClientRect().bottom ?? '')",
        deadline,
    )?;
    if let Ok(bottom) = bottom.parse::<f64>() {
        let height = f64::from(options.height).min((bottom + 1.0).ceil()).max(1.0);
        parameters["clip"] = json!({"x": 0, "y": 0, "width": options.width, "height": height, "scale": 1});
    }
    Ok(parameters)
}
