//! Fitting a hugging image's page to its size (`size`): measuring what the content needs as the page lays it out (its
//! renderers' own width, what they scroll sideways, the summary bar's widths and the box's height), laying the image
//! out for it (`size::layout`), and opening the page again at that size until it stays (`fit`). `--png` fits its page
//! once it has opened (`capture_hugging`); `--frames` and `--apng` lay one page out for every frame (`recording`).

use std::time::Instant;

use anyhow::{Context, Result};

use super::size::{Axis, Extent, Layout, Widths, content_width, layout, room, with_room};
use super::{Browser, Capture, evaluate_string, hugging, navigate, raster, scrolled, wait_ready, width};

/// How many times `fit` lays the page out again at most: a renderer drawn at another width can ask for another height,
/// and a summary bar wraps onto more lines.
const FITTINGS: usize = 3;

/// A number the page marks on the stage (`data-snapshot-stage`, its `data-<name>`), CSS px, once it knows it.
fn marked(browser: &mut Browser, session: &str, name: &str, deadline: Instant) -> Result<Option<f64>> {
    let text = evaluate_string(
        browser,
        session,
        &format!("document.querySelector('#snapshot [data-snapshot-stage]')?.dataset.{name} ?? ''"),
        deadline,
    )?;
    Ok(text.parse::<f64>().ok().filter(|px| px.is_finite() && *px > 0.0))
}

/// The page widths the summary bar takes, CSS px, measured now, once fonts have loaded: every figure on one line, and
/// its widest figure when it wraps (the page's `projectionsSnapshotSummary`); none without a summary bar.
fn summary(browser: &mut Browser, session: &str, deadline: Instant) -> Result<(Option<f64>, Option<f64>)> {
    let result = browser.call(
        "Runtime.evaluate",
        serde_json::json!({
            "expression": "document.fonts.ready.then(() => JSON.stringify(window.projectionsSnapshotSummary?.() ?? null))",
            "awaitPromise": true,
            "returnByValue": true,
        }),
        Some(session),
        deadline,
    )?;
    let measured: serde_json::Value = serde_json::from_str(result["result"]["value"].as_str().unwrap_or("null"))
        .context("The snapshot page measured its summary bar wrongly")?;
    let px = |key: &str| measured[key].as_f64().filter(|px| px.is_finite() && *px > 0.0);
    Ok((px("width"), px("least")))
}

/// What the content needs, as the page lays it out now: the page width it is drawn at (`content_width`) and the box's
/// height, as the box hugs it, or for a box that fills the page (an exact height, or `filled`, as an animation's frames
/// are drawn), the page's less what the stage has to spare, with what the stage still asks for beyond the page either
/// way. Its own width counts only when the image opens on all of
/// it: a focus the request asks for (`--focus`, `--fit`, or `--entity` the renderer opened on) frames part of it.
pub(super) fn content(browser: &mut Browser, session: &str, options: &Capture, filled: bool, deadline: Instant) -> Result<Needs> {
    Ok(measure(browser, session, options, filled, deadline)?.0)
}

/// What the content needs (`content`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Needs {
    /// The page width it is drawn at and the box's height, CSS px.
    pub size: [f64; 2],
    /// Whether its own width is more than the largest page (`raster::largest_page`): its renderer is then asked to fit
    /// it to that page (`fitting`).
    pub beyond: bool,
    /// The page width that shows what its renderers scroll sideways whole, when they do: kept (`Capture::widened`), as
    /// a page that wide no longer scrolls to say so.
    pub widened: Option<u32>,
    /// Whether it is taller than the page can be: the largest page, or at an exact width, the box its renderer is
    /// fitted to (`Capture::grow_limit`), either of which may cut it off.
    pub cut: bool,
}

impl Needs {
    /// What `self` and `other` need together: the larger of each.
    pub fn and(self, other: Needs) -> Needs {
        Needs {
            size: [self.size[0].max(other.size[0]), self.size[1].max(other.size[1])],
            beyond: self.beyond || other.beyond,
            widened: self.widened.max(other.widened),
            cut: self.cut || other.cut,
        }
    }
}

/// The page's URL for a capture `laid` out for content that `needs` it, setting `Capture::fills`: asking the renderers
/// to fit the content to the page (`width::fitted`) when its own width is more than the largest page, or the page is
/// smaller than the content at the zoom (`Layout::fitted`); an explicit focus stays as it is.
pub(super) fn fitting(options: &mut Capture, laid: &Layout, needs: Needs) -> String {
    let url = with_room(&options.url, laid.zoom);
    if !(needs.beyond || laid.fitted) {
        return url;
    }
    options.fills = true;
    width::fitted_url(&url, options.focusable)
}

/// What the content needs (`content`), and the most page height, CSS px, that may draw it smaller (`Capture::grow_limit`)
/// when that is less than the tallest page. At an exact width, the page is the box at the zoom's inverse, so a taller
/// page is a wider one, where content that fills whatever width it is given (its renderers report no width of its own)
/// lays out otherwise, and taller again: its height can't draw it smaller. It is drawn as the width's zoom draws it, its
/// renderer fitting it to the box.
fn measure(browser: &mut Browser, session: &str, options: &Capture, filled: bool, deadline: Instant) -> Result<(Needs, Option<u32>)> {
    let limits = options.size.limits(options.scale);
    // Its renderers' own width, which the image is drawn at unless it opens on part of the content. An empty state is
    // drawn at its size whatever width its renderer reports (a graph's placeholder bounds, say): there is nothing to shrink.
    let reported = marked(browser, session, "naturalWidth", deadline)?;
    let natural = reported
        .filter(|_| options.whole && !options.framed)
        .map(|own| if options.empty { own.min(f64::from(limits[0])) } else { own });
    // What a renderer whose content fills any width scrolls sideways (a table wider than its frame) is content the
    // image needs room for too. One that reports its own width (a graph) draws what its viewport scrolls to at that.
    let scrolling = match reported {
        Some(_) => None,
        None => scrolled::sideways(browser, session, deadline)?.map(|sideways| sideways.whole(options.width).ceil() as u32),
    };
    let (summary, least) = summary(browser, session, deadline)?;
    let widths = Widths {
        natural,
        summary,
        widened: options.widened.max(scrolling),
        least,
    };
    // No page is wider than the largest (`raster::largest_page`): content wider than that is fitted to it by its
    // renderer, once a capture finds it cut off there (`width::widen`).
    let own = content_width(options.size.width, limits[0], widths);
    let largest = f64::from(raster::largest_page(options.scale));
    let width = own.min(largest);
    // What the stage asks for beyond what it has: less than nothing for a stage that fills a page taller than its
    // content (an exact height), which needs only what it asks for.
    // Opened on one item (`Capture::framed`), the box keeps the page's height, framed on the item.
    let short = if options.framed {
        0.0
    } else {
        hugging::shortfall(browser, session, deadline)?
    };
    let height = match options.size.height {
        _ if filled => f64::from(options.height) + short,
        Extent::Exact(_) => f64::from(options.height) + short,
        Extent::Max(_) | Extent::Hug => {
            hugging::box_bottom(browser, session, deadline)?
                .map_or(f64::from(options.height), |bottom| (bottom + room(options.zoom)).ceil())
                + short.max(0.0)
        }
    };
    // No taller than the largest page either: content taller than that is cut off there, and the image says so
    // (`hugging::fit`).
    let mut content = [width, height.min(largest)];
    let (beyond, cut) = (own > largest, height > largest + 1.0);
    if !matches!(options.size.width, Extent::Exact(_)) || natural.is_some() {
        return Ok((
            Needs {
                size: content,
                beyond,
                widened: widths.widened,
                cut,
            },
            None,
        ));
    }
    let most = f64::from(limits[1]) / layout(options.size, [limits[0], u32::MAX], content, u32::MAX).zoom;
    // Content taller than the box its renderer is fitted to may be cut off there too.
    let boxed = content[1] > most + 1.0;
    content[1] = content[1].min(most);
    Ok((
        Needs {
            size: content,
            beyond,
            widened: widths.widened,
            cut: cut || boxed,
        },
        Some(most.ceil() as u32),
    ))
}

/// Fits a hugging image's page to its `layout`: as wide as the content needs, or the exact width at the zoom's inverse;
/// as tall as the exact height at that inverse, or the height it grew to (`hugging::open`), the capture cropped to the
/// box (`hugging::capture_parameters`). Opens the page afresh at a new size, and measures it again there, until it
/// stays. Content whose height follows its width (a table that wraps, a layout that fills its width) can keep asking for
/// another page at each: the last fitting only resizes the page to its layout, so the image is the size it was laid out
/// at, whatever the content then asks for. `cropped` says what the opening before cut off, and this what the last one
/// does.
pub(super) fn fit(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    mut cropped: Option<hugging::Cropped>,
    deadline: Instant,
) -> Result<Option<hugging::Cropped>> {
    if !options.hug {
        return Ok(cropped);
    }
    let largest = raster::largest_page(options.scale);
    let limits = options.size.limits(options.scale);
    for opening in 0..=FITTINGS {
        let (needs, most) = measure(browser, session, options, false, deadline)?;
        options.grow_limit = most;
        options.widened = needs.widened;
        let laid = layout(options.size, limits, needs.size, largest);
        options.zoom = laid.zoom;
        options.image = Some(laid.image);
        options.bound = laid.bound;
        let width = laid.page[0].min(largest);
        let height = match options.size.height {
            Extent::Exact(_) => laid.page[1].min(largest),
            // Fitted to the box by its renderer (`Capture::grow_limit`), it lays out within the page the image captures.
            Extent::Max(_) | Extent::Hug => options.grow_limit.map_or(options.height, |most| options.height.min(most)),
        };
        let url = fitting(options, &laid, needs);
        if (width, height, &url) == (options.width, options.height, &options.url) {
            return Ok(cropped);
        }
        (options.width, options.height, options.url) = (width, height, url);
        hugging::resize(browser, session, options, deadline)?;
        // The last opening keeps the zoom: an exact height keeps the page it was laid out at, and a hugging one grows to
        // what its box asks for there, which the capture takes whole up to the image's limit
        // (`hugging::capture_parameters`).
        if opening == FITTINGS && matches!(options.size.height, Extent::Exact(_)) {
            navigate(browser, session, &options.url, deadline)?;
            wait_ready(browser, session, options, deadline)?;
            return Ok(cropped);
        }
        if opening == FITTINGS {
            return hugging::open(browser, session, options, deadline);
        }
        cropped = hugging::open(browser, session, options, deadline)?;
    }
    unreachable!("the last fitting keeps the page")
}

/// Lays a hugging image out for the page as it stands, unless it was fitted (`fit`): a capture out of time
/// (`late::as_it_stands`) is no larger than the image may be, its page drawn smaller to fit.
pub(super) fn as_it_stands(browser: &mut Browser, session: &str, options: &mut Capture, deadline: Instant) -> Result<()> {
    if !options.hug || options.image.is_some() {
        return Ok(());
    }
    let height = hugging::box_bottom(browser, session, deadline)?.map_or(f64::from(options.height), |bottom| (bottom + 1.0).ceil());
    let laid = layout(
        options.size,
        options.size.limits(options.scale),
        [f64::from(options.width), height],
        raster::largest_page(options.scale),
    );
    options.zoom = laid.zoom;
    options.image = Some(laid.image);
    options.bound = laid.bound;
    Ok(())
}

/// The warning for an image that draws its content smaller than its own size by more than `width::READABLE`, or fitted
/// by its renderer into the largest page (`Capture::fills`): what share, and to fit which side.
pub(super) fn too_small(options: &Capture) -> Option<String> {
    // Fitted by its renderer at no zoom, it is drawn smaller to fit the width all the same.
    let across = (Axis::Width, options.size.limits(options.scale)[0]);
    let (axis, limit) = options
        .bound
        .or_else(|| options.fills.then_some(across))
        .filter(|_| options.fills || options.zoom < width::READABLE)?;
    Some(format!(
        "The image draws {} at {}% of its size{} to fit {limit} px of {}, so its text may be too small to read; {}",
        options.projection,
        (options.zoom * 100.0).round(),
        if options.fills { " or less" } else { "" },
        axis.name(),
        width::NARROW
    ))
}
