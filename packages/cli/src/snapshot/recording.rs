//! `--frames` and `--apng`: the animated comparison recorded as the viewer plays it, looping back and forth.

use std::time::Instant;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::{
    Browser, Capture, Mode, Request, UNSETTLED, evaluate_string, fitting, hugging, navigate, open, prepare, query, raster, shoot, size,
    wait_ready,
};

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
    pub frames: Vec<PlaybackFrame>,
    pub notices: Vec<String>,
    /// For example that the frames draw the content too small to read (`fitting::too_small`), as `Snapshot::warnings`.
    pub warnings: Vec<String>,
}

/// Renders the animated comparison as the viewer plays it looping back and forth at 1× speed, from the start of the
/// hold at the before end: one turn forward and one backward, each sampled every `frame_ms` by the page from the
/// host's own playback timeline (the renderer's step ends for that direction, its pace and the holds). Consecutive
/// frames that show the same progress are one, and the endpoints' half-holds join, so a looped image holds at each
/// end as the viewer does. Every frame is one size, the request's (`size`): a hugging axis covers what every frame of
/// the playback needs, so the card never moves (`sized`).
pub async fn record(request: Request, frame_ms: f64) -> Result<Recording> {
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
        let frames = record_frames(&mut browser, &page.session, &mut options, frame_ms, hug);
        browsers.give(browser, page)?;
        // What the size the frames were drawn at says of them, as a card's capture says it (`card::shoot`).
        frames.map(|frames| (frames, fitting::too_small(&options)))
    })
    .await;
    host.close().await;
    let ((frames, settled, cut), small) = recorded.context("Snapshot capture task failed")??;
    if cut {
        notices.push(CUT.to_owned());
    }
    if !settled {
        notices.push(UNSETTLED.to_owned());
    }
    Ok(Recording {
        frames,
        notices,
        warnings: small.into_iter().collect(),
    })
}

/// What `record` notes when the frames' content is taller than their page can be (`fitting::Needs::cut`), which can cut it
/// off.
const CUT: &str = "The frames may cut the renderer's content off: it asks for more height than they can give it; --entity \
                   ID or --focus changes opens on less of it";

/// The frames of one loop (see `record`), whether every capture settled, and whether they cut the content off at the
/// tallest page, all one size (`sized`) when `hug`.
fn record_frames(
    browser: &mut Browser,
    session: &str,
    options: &mut Capture,
    frame_ms: f64,
    hug: bool,
) -> Result<(Vec<PlaybackFrame>, bool, bool)> {
    let name = |direction: i8| if direction == 1 { "forward" } else { "backward" };
    // (progress, direction, duration) for the whole loop, from each direction's turn.
    let mut plan: Vec<(f64, i8, f64)> = Vec::new();
    for direction in [1, -1] {
        let url = format!(
            "{}{}{}{}",
            options.url,
            query("progress", if direction == 1 { "0" } else { "1" }),
            query("direction", name(direction)),
            query("turn", &frame_ms.to_string())
        );
        let deadline = Instant::now() + options.timeout;
        navigate(browser, session, &url, deadline)?;
        wait_ready(browser, session, options, deadline)?;
        let turn = evaluate_string(
            browser,
            session,
            "document.documentElement.dataset.projectionsSnapshotTurn ?? ''",
            deadline,
        )?;
        let turn: Value = serde_json::from_str(&turn).context("The snapshot page published no playback turn")?;
        for frame in turn.as_array().context("The playback turn is not a list")? {
            let progress = frame["progress"].as_f64().context("A playback frame has no progress")?;
            let duration = frame["durationMs"].as_f64().context("A playback frame has no duration")?;
            ensure!(
                (0.0..=1.0).contains(&progress) && duration > 0.0,
                "The snapshot page published an invalid playback frame"
            );
            plan.push((progress, direction, duration));
        }
    }
    let plan = join_frames(plan);
    let base = options.url.clone();
    // The first frame's size, hugging it (`sized`); every frame is drawn at it and measured, and all drawn once more at
    // the size that covers them all when one needs more, so the card never moves.
    let mut needs = match plan.first() {
        Some(&(progress, direction, _)) if hug => Some(first_needs(browser, session, options, progress, direction)?),
        _ => None,
    };
    let mut again = true;
    loop {
        if let Some(needs) = needs {
            sized(browser, session, options, &base, needs)?;
        }
        let (frames, settled, needed) = draw_frames(browser, session, options, &plan, needs.is_some())?;
        match (needs, needed) {
            (Some(had), Some(needed)) if again && more(had, needed) => {
                needs = Some(had.and(needed));
                again = false;
            }
            _ => return Ok((frames, settled, needed.or(needs).is_some_and(|needs| needs.cut))),
        }
    }
}

/// The frames of `plan` drawn on the page `options` sets, whether every capture settled, and when `measure`, what the
/// content needs across all of them (`fitting::content`, as the page fills the box).
#[allow(clippy::type_complexity)]
fn draw_frames(
    browser: &mut Browser,
    session: &str,
    options: &Capture,
    plan: &[(f64, i8, f64)],
    measure: bool,
) -> Result<(Vec<PlaybackFrame>, bool, Option<fitting::Needs>)> {
    let mut frames = Vec::with_capacity(plan.len());
    let mut settled = true;
    let mut needs: Option<fitting::Needs> = None;
    for &(progress, direction, duration_ms) in plan {
        let (png, stable) = shoot(browser, session, &at(&options.url, progress, direction), options)?;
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

/// The page URL showing `progress` played in `direction` (1 forward, -1 backward).
fn at(url: &str, progress: f64, direction: i8) -> String {
    let name = if direction == 1 { "forward" } else { "backward" };
    format!("{url}{}{}", query("progress", &progress.to_string()), query("direction", name))
}

/// What the frame at `progress` played in `direction` needs, opened hugging its content (`hugging::open`) and measured
/// (`fitting::content`): where an animation's size starts.
fn first_needs(browser: &mut Browser, session: &str, options: &mut Capture, progress: f64, direction: i8) -> Result<fitting::Needs> {
    let base = options.url.clone();
    hugging::hug(options, true);
    options.url = at(&options.url, progress, direction);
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
mod tests {
    use super::join_frames;

    #[test]
    fn a_loop_joins_holds_and_its_ends() {
        // Forward: half the hold at 0, travel, half the hold at 1. Backward: the other halves.
        let frames = vec![
            (0.0, 1, 300.0),
            (0.5, 1, 80.0),
            (1.0, 1, 300.0),
            (1.0, -1, 300.0),
            (0.5, -1, 80.0),
            (0.0, -1, 300.0),
        ];
        assert_eq!(
            join_frames(frames),
            vec![(0.0, 1, 600.0), (0.5, 1, 80.0), (1.0, 1, 600.0), (0.5, -1, 80.0)]
        );
    }
}
