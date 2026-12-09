//! What fitting a hugging card to its content (`width::fit`) reuses rather than opening the snapshot page again. Each
//! opening presents the whole document again, seconds for a comparison of thousands of items, so a page the fit has
//! already opened and measured is measured from what it has: the largest page once for every widening (`Widest`), a
//! probe as wide as the capture from the capture (`probe_measure`), and a card captured again wider opens as tall as it
//! already grew (`reopened_page_height`).

use std::time::Instant;

use anyhow::Result;

use super::{
    Browser, Capture, hugging, raster,
    width::{self, Drawn},
};

/// The content measured on the largest page (`raster::largest_page`), at its own size or fitted to that page, as
/// `needed` measures it: the same page whatever width the image was captured at, so `fit` measures it once for all its
/// widenings rather than opening the page there again each time (`widest_measure`).
#[derive(Clone)]
pub(super) struct Widest {
    /// The page's URL it was measured at: a widening that asks its renderers to fit the content (`fitted`) measures
    /// another page.
    url: String,
    pub drawn: Drawn,
    /// One pixel of its capture, CSS px.
    pub pixel: f64,
}

/// The content measured on the largest page (`Widest`): from `cache` when it holds a measure of the page's URL, else
/// measured there (`measure_at`) and kept in `cache`. A page that measured nothing isn't kept.
pub(super) fn widest_measure(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    cache: &mut Option<Widest>,
    deadline: Instant,
) -> Result<Option<Widest>> {
    if let Some(widest) = cache.as_ref().filter(|widest| widest.url == options.url) {
        return Ok(Some(widest.clone()));
    }
    let url = options.url.clone();
    let measured = width::measure_at(browser, session, options, raster::largest_page(options.scale), deadline)?;
    let pixel = 1.0 / (options.scale * options.zoom);
    *cache = measured.map(|drawn| Widest { url, drawn, pixel });
    Ok(cache.clone())
}

/// A capture's measure of the content: the page width it was captured at, each pane's drawn box, and one pixel of it.
pub(super) struct Captured<'a> {
    pub width: u32,
    pub boxes: &'a [[f64; 2]],
    pub pixel: f64,
}

/// The content measured on a page `probe` CSS px wide, finely (`width::measure_at`), and one pixel of that measure: a
/// probe as wide as the page `captured` measures the page it captured, only more finely, so that measure does instead,
/// with its pixel's error, rather than opening the same page again.
pub(super) fn probe_measure(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    probe: u32,
    captured: Captured<'_>,
    deadline: Instant,
) -> Result<Option<(Vec<[f64; 2]>, f64)>> {
    if probe == captured.width {
        return Ok(Some((captured.boxes.to_vec(), captured.pixel)));
    }
    let measured = width::measure_at(browser, session, options, probe, deadline)?;
    Ok(measured.map(|drawn| (drawn.boxes, 1.0 / (options.scale * options.zoom))))
}

/// The height, in the image's pixels, a card captured again wider opens at: `height`, the most the image is as asked
/// for, or when the card may grow (`Capture::grow`), as tall as it `grown` to at the last width, where its renderer
/// asked for that height. Opened shorter, it grows there again, and each growth opens the page afresh (`hugging::open`),
/// which for a large comparison costs seconds; opened taller than its renderer asks for there, the card hugs its
/// content all the same, and the capture is cropped to it.
fn reopened_height(height: u32, grown: f64, grow: bool) -> f64 {
    if grow { f64::from(height).max(grown) } else { f64::from(height) }
}

/// The page height, CSS px, a card captured again wider opens at (`reopened_height`), at the zoom `options` has now: at
/// most the tallest page when it may grow (`hugging::tallest_page`), so the image is never taller than the tallest
/// snapshot, else at most the `largest` page.
pub(super) fn reopened_page_height(options: &Capture, height: u32, grown: f64, largest: u32) -> u32 {
    let tallest = if options.grow { hugging::tallest_page(options) } else { largest };
    ((reopened_height(height, grown, options.grow) / options.zoom).ceil() as u32).min(tallest)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured again wider, a card that may grow opens as tall as it grew; one given `--height` keeps it.
    #[test]
    fn a_card_captured_again_opens_as_tall_as_it_grew() {
        assert_eq!(reopened_height(800, 4096.0, true), 4096.0);
        assert_eq!(reopened_height(800, 600.0, true), 800.0);
        assert_eq!(reopened_height(800, 4096.0, false), 800.0);
    }
}
