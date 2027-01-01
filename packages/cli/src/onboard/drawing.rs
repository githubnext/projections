//! Drawing changes' pictures to measure them for adopt's legibility policy ([`super::legibility`]): a change's
//! comparison drawn by its projection's renderer in a headless browser, as `--png` draws it, and read back from the
//! renderer's report of what the picture draws ([`snapshot::measure_with`]).
//!
//! A sweep keeps no comparisons for it: each holds both sides' full extractions, hundreds of megabytes for a large
//! API, so keeping one per change would grow with the sweep. A change the policy draws is compared again when its turn
//! comes ([`on_demand`]), drawn, and dropped before the next, so adopt holds one comparison at a time. It is drawn in diff mode when the renderer
//! has one, as a bookmark opens, else in its default mode, in the Changes scope for a renderer that honors it. Without a
//! browser or the Inspector's assets nothing is drawn, and the policy falls back to the comparison's changed items, with
//! a note saying why.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use anyhow::{Result, anyhow};
use serde_json::Value;

use super::legibility::Measure;
use crate::{
    assets::InspectorAssets,
    browser,
    runtime::{DefinitionSource, Runner},
    snapshot, sweep,
};

/// The viewport a picture is drawn in to measure it: a desktop window, as the person opening a bookmark sees it.
const VIEWPORT: (u32, u32) = (1280, 800);

/// What a picture is drawn with: a browser and the Inspector's assets (kept while they are the CLI's own, unpacked).
struct Tools {
    browser: PathBuf,
    assets: PathBuf,
    _unpacked: Option<InspectorAssets>,
}

/// Draws changes' pictures for one adopt, starting one browser for all of them.
pub struct Drawing {
    repo: PathBuf,
    trust: bool,
    browsers: browser::Pool,
    /// A service's Inspector assets; without them, the CLI's own.
    assets: Option<PathBuf>,
    /// Found the first time a picture is drawn, or why they can't be.
    tools: OnceLock<Result<Tools, String>>,
    cancel: Arc<AtomicBool>,
    /// A service's other renders: each picture is drawn in its turn, one render at a time.
    turn: Option<Arc<tokio::sync::Mutex<()>>>,
    /// When drawing must have stopped (a request's deadline): nothing is drawn after it, and a picture drawn before it
    /// has only until then.
    deadline: Option<Instant>,
    notes: Mutex<Vec<String>>,
}

impl Drawing {
    /// Draws with a browser it finds and the CLI's own Inspector assets, the repository's custom renderers running only
    /// with `trust`, stopping when `cancel` is set.
    pub fn new(repo: &Path, trust: bool, cancel: Arc<AtomicBool>) -> Self {
        Self {
            repo: repo.to_owned(),
            trust,
            browsers: browser::Pool::new(),
            assets: None,
            tools: OnceLock::new(),
            cancel,
            turn: None,
            deadline: None,
            notes: Mutex::new(Vec::new()),
        }
    }

    /// Draws as [`Drawing::new`] does, with a service's Inspector `assets` and its `browsers`.
    pub fn with(repo: &Path, trust: bool, assets: PathBuf, browsers: browser::Pool, cancel: Arc<AtomicBool>) -> Self {
        Self {
            browsers,
            assets: Some(assets),
            ..Self::new(repo, trust, cancel)
        }
    }

    /// Draws each picture in its `turn` among a service's other renders, and none after `deadline`.
    pub fn within(self, turn: Arc<tokio::sync::Mutex<()>>, deadline: Instant) -> Self {
        Self {
            turn: Some(turn),
            deadline: Some(deadline),
            ..self
        }
    }

    fn tools(&self) -> Result<Tools, String> {
        let browser = browser::find(None).map_err(|error| format!("{error:#}"))?;
        let (assets, unpacked) = match &self.assets {
            Some(assets) => (assets.clone(), None),
            None => {
                let unpacked = crate::assets::inspector_assets().map_err(|error| format!("{error:#}"))?;
                (unpacked.path.clone(), Some(unpacked))
            }
        };
        Ok(Tools {
            browser,
            assets,
            _unpacked: unpacked,
        })
    }

    fn note(&self, note: String) {
        let mut notes = self.notes.lock().unwrap_or_else(|error| error.into_inner());
        if !notes.contains(&note) {
            notes.push(note);
        }
    }

    /// The browser and assets pictures are drawn with, found once; `None` (noted) when there are none.
    fn ready(&self) -> Option<&Tools> {
        match self.tools.get_or_init(|| self.tools()) {
            Ok(tools) => Some(tools),
            Err(why) => {
                self.note(format!(
                    "Changes that changed many items weren't drawn to measure what their pictures draw ({why}), so they were judged by the items they changed"
                ));
                None
            }
        }
    }

    /// What the picture of `comparison`, a change of `projection`, draws: [`Measure::Drawn`] when its renderer says,
    /// [`Measure::Unreported`] when it doesn't, and [`Measure::Unmeasured`] when it couldn't be drawn (noted).
    pub fn measure(&self, projection: &str, comparison: &Value) -> Measure {
        let Some(tools) = self.ready() else {
            return Measure::Unmeasured;
        };
        let mut timeout = snapshot::paint_timeout(comparison);
        if let Some(deadline) = self.deadline {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.note(format!(
                    "Changes of {projection} weren't drawn to measure what their pictures draw once there was no time left, so they were judged by the items they changed"
                ));
                return Measure::Unmeasured;
            }
            timeout = timeout.min(left);
        }
        let request = |mode| snapshot::Request {
            locale: None,
            document: comparison.clone(),
            repo: self.repo.clone(),
            trust: self.trust,
            definition: DefinitionSource::Base,
            definition_revision: Some("working-tree".to_owned()),
            renderer_bundle: None,
            custom_renderer: snapshot::CustomRenderer::Defined,
            assets: tools.assets.clone(),
            mode,
            progress: None,
            focus: snapshot::Focus::default(),
            color_mode: snapshot::ColorMode::Light,
            page_theme: None,
            fitted: true,
            frame: snapshot::Frame::Page,
            matte: None,
            size: snapshot::Size::exact(VIEWPORT.0, VIEWPORT.1),
            scale: 1.0,
            browser: tools.browser.clone(),
            transport: browser::Transport::default(),
            sandbox: browser::Sandbox::from_environment(),
            timeout,
            cancel: self.cancel.clone(),
        };
        // Its own thread and runtime, whether or not the caller runs in one.
        let measured = std::thread::scope(|scope| {
            scope
                .spawn(|| -> Result<Option<snapshot::Drawn>> {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
                    runtime.block_on(async {
                        // Its turn among the service's renders, kept while it draws.
                        let _turn = match &self.turn {
                            Some(turn) => Some(
                                tokio::time::timeout(timeout, turn.clone().lock_owned())
                                    .await
                                    .map_err(|_| anyhow!("another render took all the time there was"))?,
                            ),
                            None => None,
                        };
                        // Diff, as a bookmark opens; the renderer's default mode only for a renderer without one, never
                        // again after a timeout or once cancelled.
                        match snapshot::measure_with(request(Some(snapshot::Mode::Diff)), &self.browsers).await {
                            Err(error) if !self.cancel.load(Ordering::SeqCst) && lacks_diff(&error) => {
                                snapshot::measure_with(request(None), &self.browsers).await
                            }
                            measured => measured,
                        }
                    })
                })
                .join()
                .unwrap_or_else(|_| Err(anyhow!("the drawing thread panicked")))
        });
        match measured {
            Ok(Some(drawn)) => Measure::Drawn(drawn),
            Ok(None) => Measure::Unreported,
            Err(error) => {
                self.note(format!(
                    "A change of {projection} couldn't be drawn to measure what its picture draws ({error:#}), so it was judged by the items it changed"
                ));
                Measure::Unmeasured
            }
        }
    }

    /// What the picture of a swept `cell` of `projection` draws, its change compared again by `runner` ([`on_demand`]).
    /// Unmeasured, without comparing it, when nothing can draw it.
    pub fn measure_cell(&self, runner: &Runner, projection: &str, cell: &Value, changes: &[sweep::Change]) -> Measure {
        if self.ready().is_none() {
            return Measure::Unmeasured;
        }
        on_demand(
            cell,
            changes,
            |change| sweep::comparison(runner, projection, change).ok().flatten(),
            |comparison| self.measure(projection, comparison),
        )
    }

    /// Why pictures weren't drawn, each once.
    pub fn notes(&self) -> Vec<String> {
        self.notes.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }
}

/// What a swept `cell`'s picture draws, from its comparison obtained only now: `compare` makes it from the cell's change
/// (found among `changes`), `draw` measures it, and it is dropped before this returns, so measuring change after change
/// holds one comparison at a time. Unmeasured when the change isn't among `changes` or can't be compared.
pub fn on_demand(
    cell: &Value,
    changes: &[sweep::Change],
    compare: impl FnOnce(&sweep::Change) -> Option<Arc<Value>>,
    draw: impl FnOnce(&Value) -> Measure,
) -> Measure {
    changes
        .iter()
        .find(|change| cell["before"] == change.before.as_str() && cell["after"] == change.after.as_str())
        .and_then(compare)
        .map_or(Measure::Unmeasured, |comparison| draw(&comparison))
}

/// Whether a picture couldn't be drawn in diff mode because its renderer has none, as the snapshot page says
/// (`The API renderer has no diff mode; it offers …`).
fn lacks_diff(error: &anyhow::Error) -> bool {
    format!("{error:#}").contains("has no diff mode")
}
