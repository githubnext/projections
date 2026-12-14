//! The image's size on each axis, independently: exactly a size (`--width`, `--height`), hugging the content up to a cap
//! (`--max-width`, `--max-height`), or, given neither, hugging it up to the hard limits (`width::widest`,
//! `hugging::tallest`). Sizes are CSS px of the image: a card frame's border box, or with `--frame none` the stage. An
//! exact box larger than its content leaves the content where its renderer puts it (graphs centred, tables at the top);
//! content larger than its box, on either axis, is drawn smaller to fit it, the same on both axes (`layout`), never cut
//! off. Like CSS, `--width` and `--height` set the size and `--max-width` and `--max-height` cap it; unlike a web page,
//! an image you don't size hugs its content in both directions, and content too big for its box is scaled down rather
//! than overflowing.

use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};

use super::{Browser, Capture, MAX_PIXELS, evaluate_string, hugging, navigate, raster, scrolled, wait_ready, width};

/// The page height, CSS px, a hugging image first opens at, before it grows to its content.
const FIRST_HEIGHT: u32 = 800;

/// The least and most a size given on either axis may be, CSS px.
const SMALLEST: u32 = 64;
const LARGEST: u32 = 4096;

/// One axis of the image's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    /// Exactly this many CSS px (`--width`, `--height`).
    Exact(u32),
    /// As much as the content takes, at most this many CSS px (`--max-width`, `--max-height`).
    Max(u32),
    /// As much as the content takes, up to the hard limits.
    Hug,
}

impl Extent {
    /// The extent the exact and the capping option of `axis` ask for: an error when both are given.
    pub fn given(exact: Option<u32>, max: Option<u32>, axis: &str) -> Result<Self> {
        match (exact, max) {
            (Some(_), Some(_)) => {
                bail!("--{axis} sets the image's {axis} and --max-{axis} caps it, so pass one of them, not both")
            }
            (Some(px), None) => Ok(Self::Exact(px)),
            (None, Some(px)) => Ok(Self::Max(px)),
            (None, None) => Ok(Self::Hug),
        }
    }

    /// The size given, exact or capping, CSS px.
    pub fn px(self) -> Option<u32> {
        match self {
            Self::Exact(px) | Self::Max(px) => Some(px),
            Self::Hug => None,
        }
    }

    /// The most the image is on this axis: the size given, else `hard`.
    fn limit(self, hard: u32) -> u32 {
        self.px().unwrap_or(hard)
    }
}

/// The image's size: its width and its height, each exact, capped or hugging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: Extent,
    pub height: Extent,
}

impl Size {
    /// An image exactly `width` by `height` CSS px.
    pub const fn exact(width: u32, height: u32) -> Self {
        Self {
            width: Extent::Exact(width),
            height: Extent::Exact(height),
        }
    }

    /// An image that hugs its content in both directions.
    pub const fn hug() -> Self {
        Self {
            width: Extent::Hug,
            height: Extent::Hug,
        }
    }

    /// Rejects sizes out of range at `scale`.
    pub fn validate(self, scale: f64) -> Result<()> {
        for px in [self.width.px(), self.height.px()].into_iter().flatten() {
            ensure!(
                (SMALLEST..=LARGEST).contains(&px),
                "--width, --height, --max-width and --max-height must be {SMALLEST}-{LARGEST} CSS pixels"
            );
            ensure!(
                f64::from(px) * scale <= MAX_PIXELS,
                "The snapshot would exceed {MAX_PIXELS} pixels on a side; reduce --scale or the image's size"
            );
        }
        Ok(())
    }

    /// The page, CSS px, an image first opens at: its size where one is given, else `width::NARROWEST` wide and
    /// `FIRST_HEIGHT` tall, which a hugging image then fits to its content. An exact height opens at least
    /// `FIRST_HEIGHT` tall, so its renderer has room to lay its content out and ask for its height, which the page is
    /// then fitted to (`fit`), unless the page isn't fitted (`fitted` false: `Frame::Page`).
    pub fn first(self, fitted: bool) -> [u32; 2] {
        let height = match self.height {
            Extent::Exact(px) if fitted => px.max(FIRST_HEIGHT),
            Extent::Exact(px) => px,
            Extent::Max(px) => px,
            Extent::Hug => FIRST_HEIGHT,
        };
        [self.width.px().unwrap_or(width::NARROWEST), height]
    }

    /// The most the image is on each axis at `scale`, CSS px: the size given, else the hard limits.
    pub fn limits(self, scale: f64) -> [u32; 2] {
        [self.width.limit(width::widest(scale)), self.height.limit(hugging::tallest(scale))]
    }
}

/// Which axis's limit an image drawn smaller than its content was drawn smaller for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Width,
    Height,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Self::Width => "width",
            Self::Height => "height",
        }
    }
}

/// How a page is laid out and captured to make an image (`layout`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The page's size, CSS px.
    pub page: [u32; 2],
    /// The share of its size the page is captured at (`Capture::zoom`): 1, or less for content larger than the image.
    pub zoom: f64,
    /// The image's size, CSS px: the capture's clip is this divided by `zoom`.
    pub image: [u32; 2],
    /// The axis whose limit drew the content smaller, and that limit, when it was.
    pub bound: Option<(Axis, u32)>,
    /// Whether the zoom is larger than the content's fit, so the page is no larger than the largest page: an exact box
    /// far longer on one side than the content's shape, whose page at the content's zoom would be wider or taller than
    /// any page lays out. Its renderer is asked to fit the content to the page (`width::fitted`).
    pub fitted: bool,
}

/// The layout of an image of `size`, at most `limits`, whose content needs a page `content[0]` CSS px wide and a box
/// `content[1]` tall: one zoom that fits the content into the limits on both axes, never above 1; then each exact axis
/// as given, and each hugging one as large as the content drawn at that zoom. The page is the image at the zoom's
/// inverse: a box exactly sized larger than its content leaves the renderer room around it, and one smaller draws it
/// smaller, the same on both axes. No page side is larger than `largest` CSS px (`raster::largest_page`): an exact box
/// whose page would be is drawn at a larger zoom, its renderer fitting the content to the page (`Layout::fitted`).
pub fn layout(size: Size, limits: [u32; 2], content: [f64; 2], largest: u32) -> Layout {
    let need = |extent: Extent, content: f64| {
        match extent {
            Extent::Exact(px) => content.max(f64::from(px)),
            Extent::Max(_) | Extent::Hug => content,
        }
        .max(1.0)
    };
    let needs = [need(size.width, content[0]), need(size.height, content[1])];
    let fits = [f64::from(limits[0]) / needs[0], f64::from(limits[1]) / needs[1]];
    let fit = fits[0].min(fits[1]).min(1.0);
    // An exact side is the page's at the zoom's inverse, which must be within the largest page.
    let least = [size.width, size.height]
        .iter()
        .filter_map(|extent| match extent {
            Extent::Exact(px) => Some(f64::from(*px) / f64::from(largest)),
            Extent::Max(_) | Extent::Hug => None,
        })
        .fold(0.0, f64::max);
    let zoom = fit.max(least).min(1.0);
    let bound = (zoom < 1.0).then(|| {
        if fits[0] <= fits[1] {
            (Axis::Width, limits[0])
        } else {
            (Axis::Height, limits[1])
        }
    });
    let most = (f64::from(largest) * zoom).floor() as u32;
    let image = |extent: Extent, need: f64, limit: u32| match extent {
        Extent::Exact(px) => px,
        Extent::Max(_) | Extent::Hug => ((need * zoom).ceil() as u32).min(limit).min(most),
    };
    let image = [image(size.width, needs[0], limits[0]), image(size.height, needs[1], limits[1])];
    let page = |image: u32| ((f64::from(image) / zoom).ceil() as u32).min(largest);
    Layout {
        page: [page(image[0]), page(image[1])],
        zoom,
        image,
        bound,
        fitted: zoom > fit,
    }
}

/// What a hugging image's page width is drawn from (`content_width`), CSS px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    /// The page width that draws the content whole at its own size, when every renderer reports its width (the page's
    /// `data-natural-width`): renderers whose content fills whatever width they are given report none.
    pub natural: Option<f64>,
    /// The page width the summary bar takes on one line (the page's `data-summary-width`).
    pub summary: Option<f64>,
    /// The page width a capture that cut the content off widened it to (`width::widen`), or that shows what a
    /// renderer scrolls sideways whole (a table wider than its frame, `scrolled::sideways`).
    pub widened: Option<u32>,
    /// The least page width the summary bar wraps to (the page's `data-summary-least`): its widest figure. A narrower
    /// image would cut a figure off, so the content is drawn smaller instead.
    pub least: Option<f64>,
}

/// The page width an image of `width`, at most `limit` CSS px wide, gives its content: the content's own width when its
/// renderers report one, else the width given, or `width::NARROWEST` for content that fills whatever width it is given,
/// as wide as it was widened to when that cut it off, and wide enough for the summary bar on one line up to the limit
/// (it wraps beyond), and for its widest figure past it. An exact width is at least the width given (`layout`).
pub fn content_width(width: Extent, limit: u32, widths: Widths) -> f64 {
    let first = f64::from(width.px().unwrap_or(width::NARROWEST));
    let own = match width {
        Extent::Exact(_) => widths.natural.unwrap_or(first),
        Extent::Max(_) | Extent::Hug => widths
            .natural
            .unwrap_or(first)
            .max(widths.summary.unwrap_or(0.0).min(f64::from(limit))),
    };
    own.max(widths.widened.map_or(0.0, f64::from)).max(widths.least.unwrap_or(0.0))
}

/// The snapshot page's query parameter for the room, CSS px, around the card frame (its `room`).
const ROOM: &str = "&room=";

/// `url` asking for `room` CSS px around the card frame: none past the page's own pixel. A page captured smaller
/// (`Capture::zoom`) keeps a whole pixel of the image's around the card, so its anti-aliased edge is never cut.
pub(super) fn with_room(url: &str, zoom: f64) -> String {
    let base = match url.find(ROOM) {
        Some(start) => {
            let rest = &url[start + ROOM.len()..];
            let end = rest.find('&').map_or(url.len(), |index| start + ROOM.len() + index);
            format!("{}{}", &url[..start], &url[end..])
        }
        None => url.to_owned(),
    };
    let room = room(zoom) as u32;
    if room > 1 { format!("{base}{ROOM}{room}") } else { base }
}

/// Whether `focus` opens the image on all of the content: no focus at all, or `--focus all` (with `--fit` or not), but not
/// a comparison's changes, nor `--fit` alone, which opens a comparison on them.
pub(super) fn whole(focus: &super::Focus) -> bool {
    match focus.on {
        Some(super::FocusOn::All) => true,
        Some(super::FocusOn::Changes) => false,
        None => !focus.fit,
    }
}

/// The room, CSS px, a page captured at `zoom` keeps around the card frame: a whole pixel of the image's.
pub(super) fn room(zoom: f64) -> f64 {
    (1.0 / zoom).ceil()
}

/// How many times `fit` lays the page out again at most: a renderer drawn at another width can ask for another height,
/// and a summary bar wraps onto more lines.
const FITTINGS: usize = 3;

/// A number the page marks on the stage (`data-<name>`), CSS px, once it knows it.
fn marked(browser: &mut Browser, session: &str, name: &str, deadline: Instant) -> Result<Option<f64>> {
    let text = evaluate_string(
        browser,
        session,
        &format!("document.querySelector('#snapshot [data-requested-height]')?.dataset.{name} ?? ''"),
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
    /// Whether it is taller than the largest page, which cuts it off.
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
    // Its renderers' own width, which the image is drawn at unless it opens on part of the content.
    let reported = marked(browser, session, "naturalWidth", deadline)?;
    let natural = reported.filter(|_| options.whole && !options.framed);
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
    content[1] = content[1].min(most);
    Ok((
        Needs {
            size: content,
            beyond,
            widened: widths.widened,
            cut,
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
        if opening == FITTINGS {
            // Opened again as it is, without growing: the page keeps the size it was laid out at.
            navigate(browser, session, &options.url, deadline)?;
            wait_ready(browser, session, options, deadline)?;
            return Ok(cropped);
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

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: [u32; 2] = [4000, 4096];
    /// The largest page at `--scale 1`.
    const LARGEST: u32 = 8192;

    #[test]
    fn both_the_size_and_its_cap_on_one_axis_is_an_error() {
        assert_eq!(Extent::given(Some(640), None, "width").unwrap(), Extent::Exact(640));
        assert_eq!(Extent::given(None, Some(640), "width").unwrap(), Extent::Max(640));
        assert_eq!(Extent::given(None, None, "height").unwrap(), Extent::Hug);
        let error = Extent::given(Some(640), Some(800), "height").unwrap_err().to_string();
        assert!(
            error.contains("--height") && error.contains("--max-height") && error.contains("not both"),
            "{error}"
        );
    }

    #[test]
    fn sizes_are_checked_whether_exact_or_capping() {
        assert!(Size::exact(480, 320).validate(1.0).is_ok());
        assert!(
            Size {
                width: Extent::Max(63),
                height: Extent::Hug
            }
            .validate(1.0)
            .is_err()
        );
        assert!(
            Size {
                width: Extent::Hug,
                height: Extent::Max(4097)
            }
            .validate(1.0)
            .is_err()
        );
        assert!(
            Size {
                width: Extent::Exact(4096),
                height: Extent::Hug
            }
            .validate(3.0)
            .is_err()
        );
        assert!(Size::hug().validate(4.0).is_ok());
    }

    #[test]
    fn an_exact_axis_is_its_size_whatever_the_content() {
        let size = Size::exact(1200, 630);
        // Smaller content sits in the box: the page is the box.
        let small = layout(size, size.limits(1.0), [600.0, 300.0], LARGEST);
        assert_eq!(
            (small.image, small.page, small.zoom, small.bound),
            ([1200, 630], [1200, 630], 1.0, None)
        );
        // Larger content is drawn smaller, the same on both axes, and the box keeps its size.
        let large = layout(size, size.limits(1.0), [2400.0, 900.0], LARGEST);
        assert_eq!(
            (large.image, large.zoom, large.bound),
            ([1200, 630], 0.5, Some((Axis::Width, 1200)))
        );
        assert_eq!(large.page, [2400, 1260], "the page is the box at the zoom's inverse");
    }

    #[test]
    fn a_capped_axis_hugs_up_to_its_cap() {
        let size = Size {
            width: Extent::Max(800),
            height: Extent::Max(600),
        };
        let small = layout(size, size.limits(1.0), [480.5, 268.0], LARGEST);
        assert_eq!((small.image, small.zoom), ([481, 268], 1.0));
        let wide = layout(size, size.limits(1.0), [1600.0, 400.0], LARGEST);
        assert_eq!((wide.image, wide.zoom, wide.bound), ([800, 200], 0.5, Some((Axis::Width, 800))));
        let tall = layout(size, size.limits(1.0), [400.0, 1200.0], LARGEST);
        assert_eq!((tall.image, tall.zoom, tall.bound), ([200, 600], 0.5, Some((Axis::Height, 600))));
    }

    #[test]
    fn a_hugging_axis_hugs_up_to_the_hard_limits() {
        let hug = layout(Size::hug(), LIMITS, [640.0, 268.0], LARGEST);
        assert_eq!((hug.image, hug.page, hug.zoom), ([640, 268], [640, 268], 1.0));
        let huge = layout(Size::hug(), LIMITS, [8000.0, 1000.0], LARGEST);
        assert_eq!((huge.image, huge.zoom, huge.bound), ([4000, 500], 0.5, Some((Axis::Width, 4000))));
    }

    #[test]
    fn axes_mix_independently() {
        // Exact width, hugging height: as wide as asked, as tall as the content at that width.
        let size = Size {
            width: Extent::Exact(1200),
            height: Extent::Hug,
        };
        let layout = layout(size, size.limits(1.0), [700.0, 380.0], LARGEST);
        assert_eq!((layout.image, layout.zoom), ([1200, 380], 1.0));
        // Content taller than the hard limit draws the exact width's page wider, so the image stays 1200 px wide.
        let tall = super::layout(size, size.limits(1.0), [700.0, 8192.0], LARGEST);
        assert_eq!((tall.image, tall.bound), ([1200, 4096], Some((Axis::Height, 4096))));
        assert_eq!(tall.page, [2400, 8192]);
    }

    #[test]
    fn a_box_far_longer_than_its_content_keeps_its_size_within_the_largest_page() {
        // At the content's zoom, the page would be 75,000 px wide: drawn at a larger zoom instead, its renderer fitting
        // the content to a page no wider than the largest.
        let size = Size::exact(1200, 64);
        let laid = layout(size, size.limits(1.0), [700.0, 4000.0], LARGEST);
        assert_eq!(laid.image, [1200, 64]);
        assert!(laid.page[0] <= LARGEST && laid.page[1] <= LARGEST, "{laid:?}");
        assert!(
            laid.fitted && (f64::from(laid.page[0]) * laid.zoom - 1200.0).abs() < 1.0,
            "{laid:?}"
        );
        // Within the largest page, the content's own zoom stands.
        assert!(!layout(size, size.limits(1.0), [700.0, 100.0], LARGEST).fitted);
    }

    #[test]
    fn only_an_image_opened_on_all_of_the_content_takes_its_own_width() {
        let focus = |on, fit| super::super::Focus { on, entity: None, fit };
        assert!(whole(&focus(None, false)));
        assert!(whole(&focus(Some(super::super::FocusOn::All), false)));
        assert!(whole(&focus(Some(super::super::FocusOn::All), true)));
        assert!(!whole(&focus(Some(super::super::FocusOn::Changes), false)));
        assert!(!whole(&focus(None, true)), "--fit alone opens a comparison on its changes");
    }

    #[test]
    fn a_page_drawn_smaller_keeps_a_whole_pixel_of_room_around_the_card() {
        assert_eq!(with_room("http://x/?view=snapshot&hug=1", 1.0), "http://x/?view=snapshot&hug=1");
        assert_eq!(
            with_room("http://x/?view=snapshot&hug=1", 0.4),
            "http://x/?view=snapshot&hug=1&room=3"
        );
        assert_eq!(
            with_room("http://x/?view=snapshot&room=3&hug=1", 0.9),
            "http://x/?view=snapshot&hug=1&room=2"
        );
        assert_eq!(
            with_room("http://x/?view=snapshot&room=3&hug=1", 1.0),
            "http://x/?view=snapshot&hug=1"
        );
    }

    #[test]
    fn a_hugging_width_is_the_content_s_own_at_least_the_summary_s() {
        let natural = Widths {
            natural: Some(612.0),
            summary: Some(700.0),
            widened: None,
            least: None,
        };
        assert_eq!(
            content_width(Extent::Hug, 4000, natural),
            700.0,
            "the summary bar sets the least width"
        );
        // At a cap narrower than the summary, the bar wraps: it doesn't widen the content past the cap.
        assert_eq!(content_width(Extent::Max(480), 480, natural), 612.0);
        // An exact width ignores the summary, which wraps in it.
        assert_eq!(content_width(Extent::Exact(480), 480, natural), 612.0);
        // Content that fills whatever width it is given: the width given, else the narrowest default.
        let fills = Widths::default();
        assert_eq!(content_width(Extent::Hug, 4000, fills), f64::from(width::NARROWEST));
        assert_eq!(content_width(Extent::Max(900), 900, fills), 900.0);
        // Content a capture found cut off is as wide as it was widened to.
        let widened = Widths {
            widened: Some(2200),
            ..natural
        };
        assert_eq!(content_width(Extent::Hug, 4000, widened), 2200.0);
        // A summary figure wider than the cap draws the content smaller rather than cutting the figure off.
        let figure = Widths {
            natural: None,
            least: Some(520.0),
            ..natural
        };
        assert_eq!(content_width(Extent::Max(480), 480, figure), 520.0);
        assert_eq!(content_width(Extent::Exact(400), 400, figure), 520.0);
    }
}
