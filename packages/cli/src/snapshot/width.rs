//! A card frame as wide as the renderer's content. Renderers that fit their content to their frame's width open at
//! their smallest readable text when fitting would draw it smaller, and cut off what doesn't fit.
//!
//! Once the image is captured at the width asked for (or `NARROWEST`), the page's estimate of the width its content
//! asks for (`data-requested-width`, each pane's reported aspect times the height it asks for, see the Inspector's
//! `requestedWidth`) tells whether it may have been cut off. The estimate can overstate it (a renderer can keep a frame
//! taller than its content), so the page is then laid out wider, where its renderer draws the content whole at its own
//! size, and the content's drawn box measured from the page's pixels there and at the first width (`measure`): its
//! height gives the scale it opened at, and so the width it had, which says whether its frame cut it off. A frame can
//! cut off the tallest of the content too, which makes that scale too small, so the page is also opened at the first
//! width asking its renderers to fit the content whole (`fitted`): content drawn otherwise there was cut off. With an
//! explicit width, a warning says so; without one (`Capture::fit_width`), the page is opened again, fresh, as wide as
//! the content at its own size, up to `WIDEST_PAGE`, and a page wider than the image may be (`widest`) is drawn at a
//! lower density so the image is that wide: the content scaled down rather than cut off, with a warning below
//! `READABLE`. Content that fills even `WIDEST_PAGE`, where its renderer opens at its smallest readable text and cuts
//! off the rest, is opened fitted to it.

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::{Browser, Capture, MAX_PIXELS, evaluate_string, hugging, navigate, pause};

/// The narrowest a fitted snapshot is, in CSS pixels: the width `--png` draws at when the content is narrower.
pub const NARROWEST: u32 = 1280;

/// The widest a fitted snapshot's image is, in CSS pixels, before content wider than it is scaled down to fit.
const WIDEST_IMAGE: u32 = 4000;

/// The widest page a fitted snapshot lays out, in CSS pixels: `rendererLimits.maxHeight`, the largest frame edge the
/// renderer protocol sizes. Content wider than that is fitted to it by its renderer, and drawn at a fifth of the size.
const WIDEST_PAGE: u32 = 20_000;

/// The smallest share of its own size the image draws a renderer's content at before it warns that the text may be too
/// small to read. At 0.6, body text (the theme's 14 px `font-size`) is drawn at 8.4 px, just above the smallest text a
/// renderer ever opens at (the SDK's 8 px `openingFloorPx`, adopted after fitted graphs drew their text at 2 to 6 px);
/// any smaller and body text falls below that floor, and the theme's smallest (12 px) text to 7 px or less.
pub const READABLE: f64 = 0.6;

/// How far, as a share of the frame's width, the content may reach beyond it and still count as fitting.
const SLACK: f64 = 0.02;

/// Room, CSS px, a fitted frame leaves on each side of its content's drawn extent: a renderer's padding around it.
const PADDING: f64 = 40.0;

/// The widest probe image `measure` captures, in device pixels: dense enough on the widest page that a hairline border
/// still stands out from the background.
const PROBE_PIXELS: f64 = 8000.0;

/// How many levels a channel of a pixel differs from the background's for `measure` to count it as content: more than
/// the faint patterns a renderer draws on its background (the graph renderers' dot grid is 17 levels darker), less than
/// a border or text.
const DIFFERS: u8 = 24;

/// The suggestion every warning ends with.
const NARROW: &str = "--entity ID or --focus changes narrows the view";

/// The widest image at `scale`: `WIDEST_IMAGE`, and at most `MAX_PIXELS` device pixels.
pub(super) fn widest(scale: f64) -> u32 {
    ((MAX_PIXELS / scale).floor() as u32).min(WIDEST_IMAGE)
}

/// The page width the renderers' content asks for, by the page's estimate, once the page knows it.
fn estimate(browser: &mut Browser, session: &str, deadline: Instant) -> Result<Option<f64>> {
    let text = evaluate_string(
        browser,
        session,
        "document.querySelector('#snapshot [data-requested-width]')?.dataset.requestedWidth ?? ''",
        deadline,
    )?;
    Ok(text.parse::<f64>().ok().filter(|width| width.is_finite() && *width > 0.0))
}

/// The renderers' frames on the page, left to right or top to bottom: each one's left edge, top edge, width and height.
fn frames(browser: &mut Browser, session: &str, deadline: Instant) -> Result<Vec<[f64; 4]>> {
    let text = evaluate_string(
        browser,
        session,
        "JSON.stringify([...document.querySelectorAll('#snapshot .ph-frame-host')].map(frame => { \
         const box = frame.getBoundingClientRect(); return [box.left, box.top, box.width, box.height] }))",
        deadline,
    )?;
    serde_json::from_str(&text).context("The snapshot page described its frames wrongly")
}

/// The page's URL asking its renderers to fit the content whole, whatever size that draws its text at: everything, or
/// what the request focuses on.
fn fitted(options: &Capture) -> String {
    if options.focusable {
        // A comparison asked only to fit opens on its changes.
        format!("{}&focus=all&fit=1", options.url)
    } else if options.url.contains("&fit=1") {
        options.url.clone()
    } else {
        format!("{}&fit=1", options.url)
    }
}

/// The renderers' frames on the page (`frames`) and the content's drawn box in each, `[width, height]` in CSS px, from
/// a capture of the page: the columns and rows
/// that differ from the frame's background (the colour most of its left edge has), leaving out a band 16 px wide along
/// its edges for the columns' and rows' far ends, which a card's rounded corners clip. The capture is at most
/// `PROBE_PIXELS` wide; its pixels are read in the page, from the capture's own bytes.
#[allow(clippy::type_complexity)]
fn measure(browser: &mut Browser, session: &str, options: &Capture, deadline: Instant) -> Result<Option<(Vec<[f64; 4]>, Vec<[f64; 2]>)>> {
    let frames = frames(browser, session, deadline)?;
    if frames.is_empty() {
        return Ok(None);
    }
    let shot = browser.call(
        "Page.captureScreenshot",
        json!({"format": "png", "fromSurface": true, "captureBeyondViewport": false}),
        Some(session),
        deadline,
    )?;
    let data = shot["data"].as_str().context("No screenshot data")?;
    let expression = format!(
        "(async () => {{ \
           const bytes = Uint8Array.from(atob({data}), character => character.charCodeAt(0)); \
           const bitmap = await createImageBitmap(new Blob([bytes], {{type: 'image/png'}})); \
           const canvas = new OffscreenCanvas(bitmap.width, bitmap.height); \
           const context = canvas.getContext('2d'); \
           context.drawImage(bitmap, 0, 0); \
           const {{data, width}} = context.getImageData(0, 0, bitmap.width, bitmap.height); \
           const density = bitmap.width / {page}; \
           return JSON.stringify({frames}.map(([left, top, across, down]) => {{ \
             const inset = Math.min(16, across / 3, down / 3); \
             const x0 = Math.ceil(left * density) + 1, x1 = Math.floor((left + across) * density) - 2; \
             const y0 = Math.ceil(top * density) + 1, y1 = Math.floor((top + down) * density) - 2; \
             const bx0 = Math.ceil((left + inset) * density), bx1 = Math.floor((left + across - inset) * density); \
             const by0 = Math.ceil((top + inset) * density), by1 = Math.floor((top + down - inset) * density); \
             if (bx1 <= bx0 || by1 <= by0) return null; \
             const counts = new Map(); \
             for (let y = by0; y <= by1; y++) {{ \
               const at = 4 * (y * width + x0), key = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2]; \
               counts.set(key, (counts.get(key) ?? 0) + 1); \
             }} \
             const key = [...counts].sort((a, b) => b[1] - a[1])[0][0]; \
             const red = key >> 16, green = (key >> 8) & 255, blue = key & 255; \
             const differs = (x, y) => {{ \
               const at = 4 * (y * width + x); \
               return Math.abs(data[at] - red) > {DIFFERS} || Math.abs(data[at + 1] - green) > {DIFFERS} || Math.abs(data[at + 2] - blue) > {DIFFERS}; \
             }}; \
             const column = x => {{ for (let y = by0; y <= by1; y++) if (differs(x, y)) return true; return false; }}; \
             const row = y => {{ for (let x = bx0; x <= bx1; x++) if (differs(x, y)) return true; return false; }}; \
             let first = x0; while (first <= x1 && !column(first)) first++; \
             if (first > x1) return [0, 0]; \
             let last = x1; while (last > first && !column(last)) last--; \
             let high = y0; while (high <= y1 && !row(high)) high++; \
             let low = y1; while (low > high && !row(low)) low--; \
             return [(last - first + 1) / density, Math.max(0, low - high + 1) / density]; \
           }})); \
         }})()",
        data = serde_json::to_string(data)?,
        page = options.width,
        frames = serde_json::to_string(&frames)?,
    );
    let result = browser.call(
        "Runtime.evaluate",
        json!({"expression": expression, "awaitPromise": true, "returnByValue": true}),
        Some(session),
        deadline,
    )?;
    let boxes: Vec<Option<[f64; 2]>> = serde_json::from_str(result["result"]["value"].as_str().unwrap_or("[]"))
        .context("The snapshot page measured its content wrongly")?;
    Ok(boxes.into_iter().collect::<Option<Vec<_>>>().map(|boxes| (frames, boxes)))
}

/// Lays the page out `width` wide, drawn at most `PROBE_PIXELS` device pixels wide, and measures its content there.
#[allow(clippy::type_complexity)]
fn measure_at(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    width: u32,
    deadline: Instant,
) -> Result<Option<(Vec<[f64; 4]>, Vec<[f64; 2]>)>> {
    options.width = width;
    options.zoom = (PROBE_PIXELS / f64::from(width) / options.scale).min(1.0);
    hugging::resize(browser, session, options, deadline)?;
    // The renderer hears of its new frame, lays out and paints again before the page is ready once more.
    pause(&options.cancel, Duration::from_millis(300))?;
    hugging::settle(browser, session, options, deadline)?;
    measure(browser, session, options, deadline)
}

/// What a hugging card's content needs, when its frame cut it off (see `needed`).
struct Needed {
    /// The page width that shows the content whole, as its renderer opened on it.
    whole: f64,
    /// The page width that draws it at its own size.
    full: f64,
    /// Whether it fills even `WIDEST_PAGE`, which cuts it off unless its renderer is asked to fit it (`fitted`).
    fills: bool,
}

/// Whether two drawn boxes of the content, `[width, height]`, are the same within a little.
fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= (SLACK * a.max(*b)).max(4.0))
}

/// What a hugging card's content needs, once captured (see the module), when it was cut off. Lays the page out wider,
/// and opens it again fitted, to tell, which the captured image no longer depends on.
fn needed(browser: &mut Browser, session: &str, options: &mut Capture, deadline: Instant) -> Result<Option<Needed>> {
    let start = options.width;
    let page = f64::from(start);
    let Some(estimate) = estimate(browser, session, deadline)?.filter(|estimate| *estimate > page * (1.0 + SLACK)) else {
        return Ok(None);
    };
    let Some((frames, opened)) = measure(browser, session, options, deadline)? else {
        return Ok(None);
    };
    let count = frames.len();
    // Panes side by side each get half of what the page grows by; stacked panes and swipe's layers all of it.
    let columns = if count == 2 && (frames[0][0] - frames[1][0]).abs() > 1.0 {
        2.0
    } else {
        1.0
    };
    // Its own size: on the widest page its renderer fits it to that, at most at full size; then measured again on a
    // page just wide enough for every pane's, drawn at a higher density, for a finer measure of its height.
    let Some((widest_frames, widest)) =
        measure_at(browser, session, options, WIDEST_PAGE, deadline)?.filter(|(_, boxes)| boxes.len() == count)
    else {
        return Ok(None);
    };
    let fills = widest_frames
        .iter()
        .zip(&widest)
        .any(|(frame, [width, _])| width + 2.0 * PADDING >= frame[2] - 2.0);
    let lack = frames
        .iter()
        .zip(&widest)
        .map(|(frame, [width, _])| width + 4.0 * PADDING - frame[2])
        .fold(0.0, f64::max);
    let probe = ((page + columns * lack).ceil() as u32).clamp(start, WIDEST_PAGE);
    let Some((_, probed)) = measure_at(browser, session, options, probe, deadline)?.filter(|(_, boxes)| boxes.len() == count) else {
        return Ok(None);
    };
    // Where the probe still cuts a pane off or fits it smaller, the widest page's coarser measure stands.
    let own: Vec<[f64; 2]> = probed
        .iter()
        .zip(&widest)
        .map(|(probed, widest)| {
            if (probed[0] - widest[0]).abs() <= (SLACK * widest[0]).max(4.0) {
                *probed
            } else {
                *widest
            }
        })
        .collect();
    let (mut whole, mut full, mut cut) = (f64::NEG_INFINITY, f64::NEG_INFINITY, false);
    for ((frame, [_, opened_height]), [own_width, own_height]) in frames.iter().zip(&opened).zip(&own) {
        if *own_height <= 0.0 || *own_width <= 0.0 {
            continue;
        }
        // The scale it opened at, from its height, which the frame's width doesn't cut.
        let scale = (opened_height / own_height).min(1.0);
        let opened_width = own_width * scale;
        cut |= opened_width > (frame[2] - 2.0) * (1.0 + SLACK);
        whole = whole.max(opened_width + 2.0 * PADDING - frame[2]);
        full = full.max(own_width + 2.0 * PADDING - frame[2]);
    }
    let mut whole = page + columns * whole.max(0.0);
    if !cut {
        // The frame can cut off the content's tallest parts too, which leaves too little height for that scale: opened
        // at the first width asking its renderers to fit it whole, content drawn other than it opened was cut off, as
        // wide as the page's estimate says.
        options.width = start;
        options.zoom = 1.0;
        hugging::resize(browser, session, options, deadline)?;
        navigate(browser, session, &fitted(options), deadline)?;
        pause(&options.cancel, Duration::from_millis(300))?;
        hugging::settle(browser, session, options, deadline)?;
        let Some((_, whole_boxes)) = measure(browser, session, options, deadline)?.filter(|(_, boxes)| boxes.len() == count) else {
            return Ok(None);
        };
        cut = opened.iter().zip(&whole_boxes).any(|(opened, fitted)| !same(*opened, *fitted));
        whole = whole.max(estimate);
    }
    Ok(cut.then(|| Needed {
        whole,
        full: page + columns * full.max(0.0),
        fills,
    }))
}

/// After a hugging card is captured at the width asked for, when its content was cut off: with an explicit width, a
/// warning; without one, whether to capture it again at the width (and density, and most height) this sets in
/// `options`, with a warning when that draws it too small to read (below `READABLE`). `height` is the most the image
/// is, as asked for.
fn widen(browser: &mut Browser, session: &str, options: &mut Capture, height: u32, deadline: Instant) -> Result<(bool, Option<String>)> {
    if !options.hug {
        return Ok((false, None));
    }
    let given = options.width;
    let Some(Needed { whole, full, fills }) = needed(browser, session, options, deadline)? else {
        return Ok((false, None));
    };
    let projection = &options.projection;
    if !options.fit_width {
        return Ok((
            false,
            Some(format!(
                "The image cuts off part of {projection}, which may hide changed items: its content needs about {} px of \
                 width, more than the {given} px it is given; without --width the image fits it, and {NARROW}",
                whole.round()
            )),
        ));
    }
    // At its own size, which a page wider than the image may be draws smaller; content that fills even the widest
    // page, fitted to it by its renderer, smaller still.
    options.width = (full.ceil() as u32).clamp(given, WIDEST_PAGE);
    if fills {
        options.url = fitted(options);
    }
    let widest = widest(options.scale);
    options.zoom = if options.width > widest {
        f64::from(widest) / f64::from(options.width)
    } else {
        1.0
    };
    // The page keeps its layout and draws at a lower density, so `height` stays what the image may be.
    options.height = ((f64::from(height) / options.zoom).ceil() as u32).min(WIDEST_PAGE);
    let warning = (options.zoom < READABLE).then(|| {
        format!(
            "The image draws {projection} at {}% of its size{} to fit {widest} px of width, so its text may be too small \
             to read; {NARROW}",
            (options.zoom * 100.0).round(),
            if fills { " or less" } else { "" }
        )
    });
    Ok((true, warning))
}

/// After a hugging card is captured (`first`) at the width asked for, with at most `height`: `first`, or when its
/// content was cut off and the request lets it, the card captured again by `capture`, opened afresh at the content's
/// width (a renderer keeps the view it opened on as its frame resizes); and a warning when the image cuts the content
/// off or draws it too small to read (see `widen`).
pub(super) fn fit<T>(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    height: u32,
    first: T,
    capture: impl FnOnce(&mut Browser, &str, &mut Capture) -> Result<T>,
) -> Result<(T, Option<String>)> {
    let deadline = Instant::now() + options.timeout;
    let (again, warning) = match widen(browser, session, options, height, deadline) {
        Ok(fitted) => fitted,
        Err(error) if options.cancel.load(Ordering::SeqCst) => return Err(error),
        // The image is captured: measuring its content further only adds to it, so a failure there doesn't fail it.
        Err(error) => (
            false,
            Some(format!(
                "Could not tell whether the image cuts its content off at its width: {error:#}"
            )),
        ),
    };
    if !again {
        return Ok((first, warning));
    }
    hugging::resize(browser, session, options, deadline)?;
    Ok((capture(browser, session, options)?, warning))
}

/// How warnings name the document's projection: its title and ID, or its ID.
pub(super) fn projection(document: &Value) -> String {
    let shown = if document["format"] == "projections.comparison" {
        &document["after"]["projection"]
    } else {
        &document["projection"]
    };
    match (shown["id"].as_str(), shown["title"].as_str().filter(|title| !title.is_empty())) {
        (Some(id), Some(title)) if title != id => format!("the {title} projection ({id})"),
        (Some(id), _) => format!("the {id} projection"),
        _ => "the projection".to_owned(),
    }
}
