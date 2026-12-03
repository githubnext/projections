//! A card frame that hugs the renderer's content: the page sizes the card to it (`hug=1`) and the capture is cropped
//! to the card, at most the viewport. Content taller than the viewport grows it first, up to the tallest snapshot, when
//! the request lets it (`grow`); otherwise the image cuts the content off, and says so. `--frames` keeps every frame
//! the viewport's size.

use std::time::Instant;

use anyhow::Result;
use serde_json::{Value, json};

use super::{Browser, Capture, MAX_PIXELS, evaluate_string, wait_ready};

/// The tallest viewport a card grows to, in CSS pixels: what `--height` allows, and at most `MAX_PIXELS` device pixels.
pub(super) fn tallest(scale: f64) -> u32 {
    ((MAX_PIXELS / scale).floor() as u32).min(4096)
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
    let most = if options.grow { tallest(options.scale) } else { options.height };
    // A renderer can ask again once its stage grows, so a few rounds.
    for _ in 0..3 {
        let short = shortfall(browser, session, deadline)?;
        if short < 1.0 || options.height >= most {
            break;
        }
        options.height = (options.height + short.ceil() as u32).min(most);
        browser.call(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": options.width, "height": options.height,
                "deviceScaleFactor": options.scale, "mobile": false,
                "screenWidth": options.width, "screenHeight": options.height,
            }),
            Some(session),
            deadline,
        )?;
        // The page lays itself out at the new size in its next frames.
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
        wait_ready(browser, session, options, deadline)?;
    }
    let short = shortfall(browser, session, deadline)?;
    let needed = options.height + short.ceil() as u32;
    let tallest = tallest(options.scale);
    // An explicit height is the most the image is, which a renderer fitted to its stage only draws smaller in.
    if short < 1.0 || !(options.grow || needed > tallest) {
        return Ok(None);
    }
    let limit = if needed > tallest {
        format!("the tallest snapshot, {tallest} px at this --scale; --focus changes or --entity ID opens on less of it")
    } else {
        format!("the {} px it grew to", options.height)
    };
    Ok(Some(format!(
        "The image cuts the renderer's content off or draws it smaller: it asked for {needed} px of height, more than {limit}"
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
