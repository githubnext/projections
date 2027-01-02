//! Recording a playback: stepped in place, as opening the page again draws it, and within its regression budget.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use super::{ColorMode, Recording, Request, Stepping, join_frames, record_stepping};
use crate::browser;
use crate::runtime::DefinitionSource;
use crate::snapshot::{CustomRenderer, Focus, Frame, Size};

/// A small saved comparison the architecture renderer plays in three steps.
const SERVICES: &str = include_str!("../../../../../examples/mermaid/test/fixtures/services.comparison.json");

/// The built Inspector client, which the snapshot page is part of.
fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../host/inspector/dist/client")
}

/// A browser, or `None` (with a message) to skip when it or the Inspector client is missing, except in CI.
fn prerequisites() -> Option<PathBuf> {
    let required = std::env::var_os("CI").is_some();
    if !assets().join("renderers/index.json").is_file() {
        assert!(!required, "build the Inspector client first");
        eprintln!("skipping: the Inspector client is not built (npm run build -w @githubnext/projections-inspector)");
        return None;
    }
    match browser::find(None) {
        Ok(path) => Some(path),
        Err(error) => {
            assert!(!required, "{error}");
            eprintln!("skipping: {error}");
            None
        }
    }
}

/// Records a small comparison the architecture renderer plays in three steps, in `color_mode` and then `also`, hugging
/// its content as `compare` draws it, each sample stepped as `stepping` says.
async fn record(browser: &Path, color_mode: ColorMode, also: &[ColorMode], fps: f64, stepping: Stepping) -> Recording {
    let document = serde_json::from_str(SERVICES).unwrap();
    let repo = tempfile::tempdir().unwrap();
    let request = Request {
        locale: None,
        document,
        repo: repo.path().to_owned(),
        trust: false,
        definition: DefinitionSource::Base,
        definition_revision: None,
        renderer_bundle: None,
        custom_renderer: CustomRenderer::Defined,
        assets: assets(),
        mode: None,
        progress: None,
        focus: Focus::default(),
        color_mode,
        page_theme: None,
        fitted: true,
        frame: Frame::Card,
        matte: None,
        size: Size::hug(),
        scale: 1.0,
        browser: browser.to_owned(),
        transport: browser::Transport::default(),
        sandbox: browser::Sandbox::from_environment(),
        timeout: Duration::from_secs(60),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    record_stepping(request, 1000.0 / fps, also, stepping).await.unwrap()
}

/// Whether two recordings are the same frames: the same samples, each the same image, byte for byte.
fn same_frames(name: &str, recorded: &[super::PlaybackFrame], expected: &[super::PlaybackFrame]) {
    assert_eq!(recorded.len(), expected.len(), "{name}: as many frames");
    for (index, (frame, other)) in recorded.iter().zip(expected).enumerate() {
        assert_eq!(
            (frame.progress, frame.direction, frame.duration_ms),
            (other.progress, other.direction, other.duration_ms),
            "{name}: frame {index}'s sample"
        );
        assert!(
            frame.png == other.png,
            "{name}: frame {index} at progress {} is another image",
            frame.progress
        );
    }
}

/// The most entries a page's navigation history keeps, which is what counts its navigations: a recording that opens the
/// page more often than this can't be counted.
const HISTORY_ENTRIES: usize = 50;

/// A recording opens the page a fixed number of times, however many frames it draws, and steps it in place
/// through the playback, drawing each frame as opening the page at it draws it; its other color mode is drawn on the
/// same page, as a recording in that color mode alone draws it, opening nothing more.
#[tokio::test(flavor = "multi_thread")]
async fn a_recording_steps_one_page_through_its_playback_and_draws_what_opening_it_again_draws() {
    let Some(browser) = prerequisites() else {
        return;
    };
    let reopened = record(&browser, ColorMode::Light, &[], 2.0, Stepping::Reload).await;
    let stepped = record(&browser, ColorMode::Light, &[], 2.0, Stepping::InPlace).await;
    same_frames("stepped in place", &stepped.frames, &reopened.frames);
    assert!(stepped.frames.len() > 4, "{} frames", stepped.frames.len());
    assert!(
        reopened.navigations < HISTORY_ENTRIES,
        "{} navigations fill the history",
        reopened.navigations
    );
    assert!(
        reopened.navigations >= stepped.navigations + stepped.frames.len() - 1,
        "opened again for every frame: {} navigations against {}",
        reopened.navigations,
        stepped.navigations
    );
    let fewer = record(&browser, ColorMode::Light, &[ColorMode::Dark], 1.0, Stepping::InPlace).await;
    assert!(fewer.frames.len() < stepped.frames.len());
    assert_eq!(
        fewer.navigations, stepped.navigations,
        "fewer frames and another color mode open the page no more often"
    );
    let both = record(&browser, ColorMode::Light, &[ColorMode::Dark], 2.0, Stepping::InPlace).await;
    assert_eq!(both.navigations, stepped.navigations);
    same_frames("light, then dark", &both.frames, &stepped.frames);
    let dark = record(&browser, ColorMode::Dark, &[], 2.0, Stepping::InPlace).await;
    assert_eq!(both.others.len(), 1);
    same_frames("dark from the same page", &both.others[0], &dark.frames);
}

/// How many items the budget's synthetic model graph has: large enough that opening the page takes seconds, small
/// enough to record in CI time.
const BUDGET_MODELS: usize = 400;
/// The size the budget's frames are drawn at, CSS px: exact, so each capture is cheap and the time is the page's.
const BUDGET_SIZE: [u32; 2] = [1280, 800];
/// The frames a second the budget's recording samples playback at.
const BUDGET_FPS: f64 = 2.0;
/// The most documents a recording may load, however many frames it draws: one to plan the loop, the hugging card's
/// openings and the sized page, and once more when a later frame needs a larger size.
const BUDGET_NAVIGATIONS: usize = 8;
/// The most a recorded frame may take on average, as a share of the time it takes to open the page and draw it once.
const BUDGET_FRAME_SHARE: f64 = 0.5;

/// A dbt-like model graph of `count` models in layers, each depending on up to three in the layer before, as a saved
/// extraction drawn by the dependencies renderer; `after` removes some, changes some and adds a few.
fn models(count: usize, after: bool) -> serde_json::Value {
    let layers = ["source", "stg", "int", "fct", "dim"];
    let span = count / layers.len();
    let id = |index: usize| format!("model:{}_{index}", layers[(index / span).min(layers.len() - 1)]);
    let removed = |index: usize| after && index % 41 == 17;
    let mut entities = Vec::new();
    let mut relationships = Vec::new();
    for index in (0..count).filter(|index| !removed(*index)) {
        let version = if after && index % 29 == 3 { "2.0.0" } else { "1.0.0" };
        entities.push(serde_json::json!({"id": id(index), "kind": "package", "label": id(index), "data": {"version": version}}));
        if index < span {
            continue;
        }
        let mut targets: Vec<usize> = [1, 3, 7].iter().map(|step| index - span + (index * step) % span).collect();
        targets.sort_unstable();
        targets.dedup();
        for target in targets.into_iter().filter(|target| !removed(*target)) {
            relationships.push(
                serde_json::json!({"id": format!("{}->{}", id(index), id(target)), "kind": "dependencies",
                "from": id(index), "to": id(target), "data": {"type": "dependencies"}}),
            );
        }
    }
    if after {
        for added in 0..6 {
            let new = format!("model:fct_new_{added}");
            entities.push(serde_json::json!({"id": new, "kind": "package", "label": new, "data": {"version": "1.0.0"}}));
            relationships.push(
                serde_json::json!({"id": format!("{new}->{}", id(count - 1 - added)), "kind": "dependencies",
                "from": new, "to": id(count - 1 - added), "data": {"type": "dependencies"}}),
            );
        }
    }
    let extraction = serde_json::json!({"protocolVersion": 0, "schema": "graph/v0", "entities": entities, "relationships": relationships});
    let comparison: serde_json::Value = serde_json::from_str(SERVICES).unwrap();
    let mut document = comparison[if after { "after" } else { "before" }].clone();
    let projection = serde_json::json!({"id": "models", "renderer": "dependencies", "title": "Models"});
    for (key, value) in projection.as_object().unwrap() {
        document["projection"][key] = value.clone();
        document["provenance"]["definition"][key] = value.clone();
    }
    let normalized = crate::engine("normalize", serde_json::json!({"extraction": extraction})).unwrap();
    document["digest"] = crate::engine("canonicalize", serde_json::json!({"extraction": normalized})).unwrap()["digest"].clone();
    document["extraction"] = normalized;
    document
}

/// The regression budget of recording a large comparison (githubnext/projections#1603): its loop opens the page a
/// fixed number of times, not once a frame, and a frame takes well under what opening the page and drawing it once
/// takes, which is what every frame took when each was a navigation.
#[tokio::test(flavor = "multi_thread")]
async fn recording_a_large_comparison_opens_its_page_a_fixed_number_of_times_and_each_frame_costs_little() {
    let Some(browser) = prerequisites() else {
        return;
    };
    let comparison =
        crate::artifact::compare_extractions_from(&models(BUDGET_MODELS, false), &models(BUDGET_MODELS, true), None, None).unwrap();
    let repo = tempfile::tempdir().unwrap();
    let request = |progress: Option<f64>| Request {
        locale: None,
        document: comparison.clone(),
        repo: repo.path().to_owned(),
        trust: false,
        definition: DefinitionSource::Base,
        definition_revision: None,
        renderer_bundle: None,
        custom_renderer: CustomRenderer::Defined,
        assets: assets(),
        mode: None,
        progress,
        focus: Focus::default(),
        color_mode: ColorMode::Light,
        page_theme: None,
        fitted: true,
        frame: Frame::Card,
        matte: None,
        size: Size::exact(BUDGET_SIZE[0], BUDGET_SIZE[1]),
        scale: 1.0,
        browser: browser.clone(),
        transport: browser::Transport::default(),
        sandbox: browser::Sandbox::from_environment(),
        timeout: Duration::from_secs(120),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let opened = std::time::Instant::now();
    crate::snapshot::render(request(Some(0.5))).await.unwrap();
    let fresh = opened.elapsed().as_secs_f64();
    let started = std::time::Instant::now();
    let recording = record_stepping(request(None), 1000.0 / BUDGET_FPS, &[], Stepping::InPlace)
        .await
        .unwrap();
    let per_frame = started.elapsed().as_secs_f64() / recording.frames.len() as f64;
    eprintln!(
        "{} frames, {} navigations, {per_frame:.2} s a frame, {fresh:.2} s to open and draw once",
        recording.frames.len(),
        recording.navigations
    );
    assert!(recording.frames.len() > 4 * BUDGET_NAVIGATIONS, "{} frames", recording.frames.len());
    assert!(
        recording.navigations <= BUDGET_NAVIGATIONS,
        "{} navigations for {} frames",
        recording.navigations,
        recording.frames.len()
    );
    assert!(
        per_frame <= fresh * BUDGET_FRAME_SHARE,
        "{per_frame:.2} s a frame, against {fresh:.2} s to open the page and draw it once"
    );
}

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
