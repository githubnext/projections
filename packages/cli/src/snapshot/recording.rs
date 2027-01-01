//! `--frames` and `--apng`: the animated comparison recorded as the viewer plays it, looping back and forth.
//!
//! The page is opened once for the loop and stepped through it in place (`step`, the snapshot page's
//! `snapshotPlaybackEvent`): each sample sends the renderers the next progress and direction, as the viewer's slider
//! does, and is captured once the page marks itself ready for that step (`readiness::Step`). Opening the page again for
//! every sample, as recordings once did, started the whole viewer and its renderers over each time, which for a large
//! comparison took seconds a sample. Each other color mode asked for is drawn on the same page too, switched in place
//! (`color_modes::redraw_in`), as a still's other color modes are.

use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use super::{
    Browser, Capture, ColorMode, Mode, Request, UNSETTLED, color_modes, evaluate_string, fitting, hugging, navigate, open, prepare, query,
    raster, readiness, size, stable_capture, wait_ready,
};

/// The snapshot page's event that steps its playback in place (the page's `snapshotPlaybackEvent`).
const PLAYBACK_EVENT: &str = "projections-snapshot-playback";

/// One frame of recorded playback (`record`): its image, the progress and direction it shows, and how long.
pub struct PlaybackFrame {
    pub png: Vec<u8>,
    pub progress: f64,
    /// 1 forward, -1 backward.
    pub direction: i8,
    pub duration_ms: f64,
}

/// What `record` drew.
pub struct Recording {
    /// The playback in the request's color mode.
    pub frames: Vec<PlaybackFrame>,
    /// The same playback in each other color mode `record` was asked for, in its order: the same samples at the same size.
    pub others: Vec<Vec<PlaybackFrame>>,
    pub notices: Vec<String>,
    /// For example that the frames draw the content too small to read (`fitting::too_small`), as `Snapshot::warnings`.
    pub warnings: Vec<String>,
    /// How many documents the page loaded while recording, as the browser's navigation history counts them.
    #[cfg(test)]
    navigations: usize,
}

/// How a recording draws each sample after the first: stepped in place, or, to compare with, opened again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stepping {
    InPlace,
    #[cfg(test)]
    Reload,
}

/// Renders the animated comparison as the viewer plays it looping back and forth at 1× speed, from the start of the
/// hold at the before end: one turn forward and one backward, each sampled every `frame_ms` by the page from the
/// host's own playback timeline (the renderer's step ends for that direction, its pace and the holds). Consecutive
/// frames that show the same progress are one, and the endpoints' half-holds join, so a looped image holds at each
/// end as the viewer does. Every frame is one size, the request's (`size`): a hugging axis covers what every frame of
/// the playback needs, so the card never moves (`sized`). Each color mode in `also` other than the request's is recorded
/// too, on the same page at the same size (see the module).
pub async fn record(request: Request, frame_ms: f64, also: &[ColorMode]) -> Result<Recording> {
    record_stepping(request, frame_ms, also, Stepping::InPlace).await
}

async fn record_stepping(request: Request, frame_ms: f64, also: &[ColorMode], stepping: Stepping) -> Result<Recording> {
    ensure!(
        request.document["format"] == "projections.comparison",
        "--frames and --apng draw the playback of a comparison (<BASE>..<HEAD>)"
    );
    ensure!(
        matches!(request.mode, None | Some(Mode::Animated)) && request.progress.is_none(),
        "--frames and --apng draw the animated comparison's playback, so they take no --mode or --progress"
    );
    ensure!(
        frame_ms.is_finite() && (1.0..=1000.0).contains(&frame_ms),
        "--fps must be between 1 and 1000"
    );
    let hug = super::size::hugs(request.frame, request.fitted);
    let others: Vec<ColorMode> = also
        .iter()
        .copied()
        .filter(|color_mode| *color_mode != request.color_mode)
        .collect();
    let mut prepared = prepare(Request {
        mode: Some(Mode::Animated),
        ..request
    })
    .await?;
    let host = prepared.host;
    let mut notices = std::mem::take(&mut prepared.notices);
    let mut options = prepared.capture;
    let recorded = tokio::task::spawn_blocking(move || {
        let browsers = crate::browser::Pool::single_use();
        let (mut browser, page) = open(&options, &browsers)?;
        let frames = record_frames(&mut browser, &page.session, &mut options, frame_ms, hug, &others, stepping);
        #[cfg(test)]
        let frames = frames.and_then(|frames| Ok((frames, navigations(&mut browser, &page.session, &options)?)));
        browsers.give(browser, page)?;
        // What the size the frames were drawn at says of them, as a card's capture says it (`card::shoot`).
        frames.map(|frames| (frames, fitting::too_small(&options)))
    })
    .await;
    host.close().await;
    let (recorded, small) = recorded.context("Snapshot capture task failed")??;
    #[cfg(test)]
    let (recorded, navigations) = recorded;
    let (mut modes, settled, cut) = recorded;
    if cut {
        notices.push(CUT.to_owned());
    }
    if !settled {
        notices.push(UNSETTLED.to_owned());
    }
    let frames = modes.remove(0);
    Ok(Recording {
        frames,
        others: modes,
        notices,
        warnings: small.into_iter().collect(),
        #[cfg(test)]
        navigations,
    })
}

/// What `record` notes when the frames' content is taller than their page can be (`fitting::Needs::cut`), which can cut it
/// off.
const CUT: &str = "The frames may cut the renderer's content off: it asks for more height than they can give it; --entity \
                   ID or --focus changes opens on less of it";

/// The frames of one loop (see `record`) in the request's color mode and then in each of `others`, whether every capture
/// settled, and whether they cut the content off at the tallest page, all one size (`sized`) when `hug`.
#[allow(clippy::type_complexity)]
fn record_frames(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    frame_ms: f64,
    hug: bool,
    others: &[ColorMode],
    stepping: Stepping,
) -> Result<(Vec<Vec<PlaybackFrame>>, bool, bool)> {
    let plan = join_frames(playback_plan(browser, session, options, frame_ms)?);
    let base = options.url.clone();
    // The first frame's size, hugging it (`sized`); every frame is drawn at it and measured, and all drawn once more at
    // the size that covers them all when one needs more, so the card never moves.
    let mut needs = match plan.first() {
        Some(&(progress, direction, _)) if hug => Some(first_needs(browser, session, options, progress, direction)?),
        _ => None,
    };
    let mut again = true;
    let (frames, mut settled, cut) = loop {
        if let Some(needs) = needs {
            sized(browser, session, options, &base, needs)?;
        }
        let (frames, settled, needed) = draw_frames(browser, session, options, &plan, needs.is_some(), stepping, false)?;
        match (needs, needed) {
            (Some(had), Some(needed)) if again && more(had, needed) => {
                needs = Some(had.and(needed));
                again = false;
            }
            _ => break (frames, settled, needed.or(needs).is_some_and(|needs| needs.cut)),
        }
    };
    let mut modes = vec![frames];
    for &color_mode in others {
        ensure!(
            stepping == Stepping::InPlace,
            "A recording opened again for every frame draws one color mode"
        );
        color_modes::redraw_in(browser, session, options, color_mode)?;
        let (frames, stable, _) = draw_frames(browser, session, options, &plan, false, stepping, true)?;
        settled &= stable;
        modes.push(frames);
    }
    Ok((modes, settled, cut))
}

/// The samples of one loop, `(progress, direction, duration)`, from each direction's turn as the page publishes it
/// (`data-projections-snapshot-turn`): the page opened at the before end playing forward, then stepped in place to the
/// after end playing backward, so it publishes the renderer's step ends for each direction.
fn playback_plan(browser: &mut Browser, session: &str, options: &mut Capture, frame_ms: f64) -> Result<Vec<(f64, i8, f64)>> {
    let url = format!(
        "{}{}{}{}",
        options.url,
        query("progress", "0"),
        query("direction", "forward"),
        query("turn", &frame_ms.to_string())
    );
    let deadline = Instant::now() + options.timeout;
    options.step = None;
    navigate(browser, session, &url, deadline)?;
    wait_ready(browser, session, options, deadline)?;
    let mut plan = turn(browser, session, 1, deadline)?;
    step(browser, session, options, 1.0, -1, Instant::now() + options.timeout)?;
    plan.extend(turn(browser, session, -1, Instant::now() + options.timeout)?);
    Ok(plan)
}

/// The turn in `direction` the page published once it was ready, as `(progress, direction, duration)` samples.
fn turn(browser: &mut Browser, session: &str, direction: i8, deadline: Instant) -> Result<Vec<(f64, i8, f64)>> {
    let turn = evaluate_string(
        browser,
        session,
        "document.documentElement.dataset.projectionsSnapshotTurn ?? ''",
        deadline,
    )?;
    let turn: Value = serde_json::from_str(&turn).context("The snapshot page published no playback turn")?;
    let mut samples = Vec::new();
    for frame in turn.as_array().context("The playback turn is not a list")? {
        let progress = frame["progress"].as_f64().context("A playback frame has no progress")?;
        let duration = frame["durationMs"].as_f64().context("A playback frame has no duration")?;
        ensure!(
            (0.0..=1.0).contains(&progress) && duration > 0.0,
            "The snapshot page published an invalid playback frame"
        );
        samples.push((progress, direction, duration));
    }
    Ok(samples)
}

/// Steps the page's playback in place to `progress` played in `direction` (1 forward, -1 backward), the page's
/// `snapshotPlaybackEvent`, and waits until it is ready for that step (`readiness::Step`), failing when the page can't.
fn step(browser: &mut Browser, session: &str, options: &mut Capture, progress: f64, direction: i8, deadline: Instant) -> Result<()> {
    // Every step of one page has a name of its own, which the page marks once it is ready for it.
    let id = options
        .step
        .as_ref()
        .and_then(|step| step.id.parse::<u64>().ok())
        .map_or(1, |previous| previous + 1)
        .to_string();
    let detail = json!({"progress": progress, "direction": direction_name(direction), "step": id});
    // `dispatchEvent` is false when the page cancelled the event, which it does to say it steps.
    let dispatched = browser.call(
        "Runtime.evaluate",
        json!({
            "expression": format!("dispatchEvent(new CustomEvent('{PLAYBACK_EVENT}', {{detail: {detail}, cancelable: true}}))"),
            "returnByValue": true,
        }),
        Some(session),
        deadline,
    )?;
    if dispatched["result"]["value"] != json!(false) {
        bail!("The snapshot page cannot step its playback in place");
    }
    options.step = Some(readiness::Step { id, progress, direction });
    wait_ready(browser, session, options, deadline)
}

/// The frames of `plan` drawn on the page `options` sets, whether every capture settled, and when `measure`, what the
/// content needs across all of them (`fitting::content`, as the page fills the box). The first frame opens the page
/// unless it is `loaded` already, and the others step it in place (`step`).
#[allow(clippy::type_complexity)]
fn draw_frames(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    plan: &[(f64, i8, f64)],
    measure: bool,
    stepping: Stepping,
    loaded: bool,
) -> Result<(Vec<PlaybackFrame>, bool, Option<fitting::Needs>)> {
    let mut frames = Vec::with_capacity(plan.len());
    let mut settled = true;
    let mut needs: Option<fitting::Needs> = None;
    for (index, &(progress, direction, duration_ms)) in plan.iter().enumerate() {
        let (png, stable) = if (index == 0 && !loaded) || stepping != Stepping::InPlace {
            options.step = None;
            shoot(browser, session, &at(&options.url, progress, direction), options)?
        } else {
            let deadline = Instant::now() + options.timeout;
            step(browser, session, options, progress, direction, deadline)?;
            stable_capture(browser, session, options, deadline)?
        };
        settled &= stable;
        if measure {
            let content = fitting::content(browser, session, options, true, Instant::now() + options.timeout)?;
            needs = Some(needs.map_or(content, |needs| needs.and(content)));
        }
        frames.push(PlaybackFrame {
            png,
            progress,
            direction,
            duration_ms,
        });
    }
    Ok((frames, settled, needs))
}

/// Has every process of the browser collect its garbage now (a critical memory-pressure notification), as a recording
/// does before each navigation. The browser keeps the renderer frame's process across navigations, and the earlier
/// documents are garbage there that V8 doesn't collect as fast as navigations make it: when a recording opened the page
/// again for every frame, a three-step comparison at 12 frames a second ran the frame out of memory partway through.
fn release_memory(browser: &mut Browser, session: &str, deadline: Instant) -> Result<()> {
    browser.call(
        "Memory.simulatePressureNotification",
        json!({"level": "critical"}),
        Some(session),
        deadline,
    )?;
    Ok(())
}

/// Opens `url` and captures it once it has painted; returns the PNG and whether two consecutive captures matched. The
/// page's previous documents are released first (`release_memory`).
fn shoot(browser: &mut Browser, session: &str, url: &str, options: &Capture) -> Result<(Vec<u8>, bool)> {
    let deadline = Instant::now() + options.timeout;
    release_memory(browser, session, deadline)?;
    navigate(browser, session, url, deadline)?;
    wait_ready(browser, session, options, deadline)?;
    stable_capture(browser, session, options, deadline)
}

/// `forward` or `backward`, as the page names the `direction` 1 or -1.
fn direction_name(direction: i8) -> &'static str {
    if direction == 1 { "forward" } else { "backward" }
}

/// The page URL showing `progress` played in `direction` (1 forward, -1 backward).
fn at(url: &str, progress: f64, direction: i8) -> String {
    format!(
        "{url}{}{}",
        query("progress", &progress.to_string()),
        query("direction", direction_name(direction))
    )
}

/// How many documents the page has loaded, as the browser's navigation history counts them.
#[cfg(test)]
fn navigations(browser: &mut Browser, session: &str, options: &Capture) -> Result<usize> {
    let history = browser.call(
        "Page.getNavigationHistory",
        json!({}),
        Some(session),
        Instant::now() + options.timeout,
    )?;
    Ok(history["entries"].as_array().map_or(0, Vec::len))
}

/// What the frame at `progress` played in `direction` needs, opened hugging its content (`hugging::open`) and measured
/// (`fitting::content`): where an animation's size starts.
fn first_needs(browser: &mut Browser, session: &str, options: &mut Capture, progress: f64, direction: i8) -> Result<fitting::Needs> {
    let base = options.url.clone();
    hugging::hug(options, true);
    options.url = at(&options.url, progress, direction);
    options.step = None;
    let deadline = Instant::now() + options.timeout;
    let opened = hugging::open(browser, session, options, deadline);
    options.url = base;
    opened?;
    fitting::content(browser, session, options, false, deadline)
}

/// The page every frame of an animation is drawn on, the shared size decision of `--frames` (and any animation drawn
/// from them): the image laid out (`size::layout`) for what its content `needs` across the frames, so a hugging axis is
/// one size that covers every frame, and the box filling it (`fill=1`) at the layout's page and zoom.
fn sized(browser: &mut Browser, session: &str, options: &mut Capture, base: &str, needs: fitting::Needs) -> Result<()> {
    let largest = raster::largest_page(options.scale);
    let laid = size::layout(options.size, options.size.limits(options.scale), needs.size, largest);
    options.widened = needs.widened;
    options.url = format!("{base}&hug=1&fill=1");
    options.url = fitting::fitting(options, &laid, needs);
    options.hug = false;
    options.zoom = laid.zoom;
    options.image = Some(laid.image);
    options.bound = laid.bound;
    (options.width, options.height) = (laid.page[0].min(largest), laid.page[1].min(largest));
    hugging::resize(browser, session, options, Instant::now() + options.timeout)
}

/// Whether the frames drawn `needed` more than the size they were drawn at `had`: a pixel more on either side, or a
/// width beyond the largest page.
fn more(had: fitting::Needs, needed: fitting::Needs) -> bool {
    needed.size[0] > had.size[0] + 1.0 || needed.size[1] > had.size[1] + 1.0 || (needed.beyond && !had.beyond)
}

/// Joins consecutive frames that show the same thing (an endpoint looks the same in either direction), including the
/// last with the first, so the loop starts where the hold at the before end starts.
fn join_frames(frames: Vec<(f64, i8, f64)>) -> Vec<(f64, i8, f64)> {
    let same = |a: &(f64, i8, f64), b: &(f64, i8, f64)| (a.0 - b.0).abs() <= 1e-9 && (a.1 == b.1 || a.0 <= 0.0 || a.0 >= 1.0);
    let mut joined: Vec<(f64, i8, f64)> = Vec::new();
    for frame in frames {
        match joined.last_mut() {
            Some(last) if same(last, &frame) => last.2 += frame.2,
            _ => joined.push(frame),
        }
    }
    if joined.len() > 1 && same(&joined[0], joined.last().unwrap()) {
        let last = joined.pop().unwrap();
        joined[0].2 += last.2;
    }
    joined
}

#[cfg(test)]
mod tests;
