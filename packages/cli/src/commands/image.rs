//! The image options of `show` and `compare` (`--png`, `--frames`, `--apng` and how they draw), and drawing a document with
//! its real renderer in a headless browser; and `--html`, the document as one self-contained interactive page.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use clap::{Args, ValueEnum};
use serde_json::{Value, json};

use crate::{
    apng, assets, browser, html_export,
    runtime::{DefinitionSource, Runner},
    snapshot,
};

mod color_mode;
mod locale;
mod pages;
mod theme;

pub use color_mode::ColorMode;
use locale::locale_argument;
pub(super) use theme::{screenshot_theme, theme_argument};

#[derive(Clone, Copy, ValueEnum)]
pub enum Side {
    Before,
    After,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ImageMode {
    /// One frame at a transition progress (--progress)
    Animated,
    /// The before and after revisions in two panes
    SideBySide,
    /// One frame with the renderer's own static comparison
    Diff,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ImageFrame {
    /// One rounded card with a hairline border holding the renderer's content, its legend and the summary bar, transparent outside its corners; the image is the card's border box, sized as --width and --height say
    Card,
    /// The renderer's content alone, edge to edge, without the legend or the summary bar, sized as --width and --height say
    None,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum FocusOn {
    /// A comparison's changed items and the relationships between them; in the Changes scope, with the items next to them, not the rest of the scope's context
    Changes,
    /// Everything
    All,
}

/// Where `--png FILE` writes the image in `mode` when it draws more than one color mode: FILE's name with the mode
/// before its extension, or at its end without one (`files.png` in dark is `files.dark.png`).
fn themed_path(path: &Path, theme: ColorMode) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = match path.extension() {
        Some(extension) => format!("{stem}.{}.{}", theme.name(), extension.to_string_lossy()),
        None => format!("{stem}.{}", theme.name()),
    };
    path.with_file_name(name)
}

impl Png {
    /// The image's size: each axis exact (`--width`, `--height`), capped (`--max-width`, `--max-height`) or hugging its
    /// content; an error when an axis is given both ways.
    fn size(&self) -> Result<snapshot::Size> {
        Ok(snapshot::Size {
            width: snapshot::Extent::given(self.width, self.max_width, "width")?,
            height: snapshot::Extent::given(self.height, self.max_height, "height")?,
        })
    }

    /// The color modes images draw in, in order: `--color-mode`'s; light without it.
    fn color_modes(&self) -> Vec<ColorMode> {
        theme::color_modes(&self.color_mode)
    }

    /// The color mode the `--html` page opens in: the one mode `--color-mode` gives; none for both or neither, so the
    /// page follows its reader's system.
    fn page_color_mode(&self) -> Option<&'static str> {
        match self.color_mode.as_slice() {
            [mode] => Some(mode.name()),
            _ => None,
        }
    }

    /// The images `--png` writes: one for each color mode, in its order, at FILE itself for one mode, else at
    /// `themed_path`.
    fn images(&self) -> Vec<(ColorMode, PathBuf)> {
        self.themed(self.png.as_deref())
    }

    /// What `path` (`--png FILE`, `--apng FILE` or `--frames DIR`) writes for each color mode, in its order: `path`
    /// itself for one mode, else `themed_path`; nothing without it.
    fn themed(&self, path: Option<&Path>) -> Vec<(ColorMode, PathBuf)> {
        let Some(path) = path else {
            return Vec::new();
        };
        match self.color_modes().as_slice() {
            [theme] => vec![(*theme, path.to_owned())],
            themes => themes.iter().map(|theme| (*theme, themed_path(path, *theme))).collect(),
        }
    }

    /// Whether it writes anything with the document's renderer: an image, frames, an animation or a page.
    pub fn draws(&self) -> bool {
        self.png.is_some() || self.plays() || self.html.is_some() || self.pr_artifact.is_some()
    }

    /// Whether it records the playback of a comparison: as frames, an animated PNG or both.
    fn plays(&self) -> bool {
        self.frames.is_some() || self.apng.is_some()
    }

    /// The focus `--focus`, `--entity` and `--fit` ask for.
    pub fn focus(&self) -> snapshot::Focus {
        snapshot::Focus {
            on: self.focus.map(|on| match on {
                FocusOn::Changes => snapshot::FocusOn::Changes,
                FocusOn::All => snapshot::FocusOn::All,
            }),
            entity: self.entity.clone(),
            fit: self.fit,
        }
    }
}

#[derive(Args)]
#[command(
    next_help_heading = "Image",
    group(clap::ArgGroup::new("image").args(["png", "frames", "apng"]).multiple(true)),
    group(clap::ArgGroup::new("playback").args(["frames", "apng"]).multiple(true)),
    group(clap::ArgGroup::new("colored").args(["png", "frames", "apng", "html"]).multiple(true)),
    group(clap::ArgGroup::new("drawing").args(["png", "frames", "apng", "pr_artifact"]).multiple(true)),
    group(clap::ArgGroup::new("shared").args(["png", "frames", "apng", "html", "pr_artifact"]).multiple(true))
)]
pub struct Png {
    /// Also draw it with its real renderer in a headless browser, to a new PNG FILE
    #[arg(long, value_name = "FILE", conflicts_with_all = ["frames", "apng"])]
    pub png: Option<PathBuf>,
    /// Also write it to a new self-contained HTML FILE that presents it with its real renderer, interactively, from file:// with no server or network. --theme and --color-mode apply to it; the other image options don't
    #[arg(long, value_name = "FILE")]
    pub html: Option<PathBuf>,
    /// Also write a self-contained HTML FILE to publish as a GitHub pull request artifact (embedded_html): the --html
    /// page in GitHub's theme, its engine in JavaScript, presenting the comparison as saved (it holds no comparator).
    /// It shows a loading indicator from its first paint until the view has drawn, and the text summary wherever its
    /// scripts can't run. It leaves custom renderers out
    #[arg(long, value_name = "FILE", conflicts_with = "playback")]
    pub pr_artifact: Option<PathBuf>,
    /// Also write the notes and warnings drawing gives (which it says on stderr too) to a new JSON FILE, a projections.notes
    /// document, for a script that acts on them
    #[arg(long, value_name = "FILE", requires = "shared")]
    pub notes: Option<PathBuf>,
    /// Leave the Projections mark, drawn in text, out of the top of the --pr-artifact page's opening comment, which
    /// GitHub's Code view shows first; the comment still says what the file is
    #[arg(long, requires = "pr_artifact")]
    pub no_pr_artifact_art: bool,
    /// Comparisons: also draw the animated playback as the viewer loops it back and forth at 1× speed, from the start of its hold at the before end, to a new animated PNG FILE that loops forever and shows each frame for its duration; a hold is one frame. Browsers and GitHub play it; a viewer without animated PNG support shows its first frame
    #[arg(long, value_name = "FILE", conflicts_with_all = ["progress", "side"])]
    pub apng: Option<PathBuf>,
    /// Comparisons: also draw the animated playback as the viewer loops it back and forth at 1× speed, from the start of its hold at the before end, as PNG frames in the new directory DIR with frames.json, which lists each frame's file, progress, direction and duration; a hold is one frame. --apng writes the same playback as one animated PNG
    #[arg(long, value_name = "DIR", conflicts_with_all = ["progress", "side"])]
    pub frames: Option<PathBuf>,
    /// Frames a second that --apng and --frames sample playback at
    #[arg(long, value_name = "FPS", default_value_t = 12.0, requires = "playback")]
    pub fps: f64,
    /// The color mode to draw in, light or dark, or both, comma-separated (light,dark): both lays the image out once, in
    /// the first, and redraws it in the second at the same size rather than drawing it again from scratch; --png FILE
    /// then writes one image for each, the color mode before FILE's extension (--png files.png writes files.light.png and
    /// files.dark.png), and --apng FILE and --frames DIR likewise record the playback in each, on the same page. One
    /// mode is also the one the --html page opens in, unless its reader chooses one, a page framing it says one or its
    /// URL's ?color-mode= names one; both, or none, leaves the page to its reader's system [default: light]
    #[arg(long, value_enum, value_name = "MODE", value_delimiter = ',', requires = "colored")]
    pub color_mode: Vec<ColorMode>,
    /// The theme images and the --html page are drawn in, as the site that shows them: a built-in theme's name (`projector`,
    /// Projections' own; `github`, GitHub's; `claude`; `chatgpt`; `t3code`), or a theme seed, inline JSON or a JSON file
    /// (`./github` for a file named github), `{"light": {"background": …, "border": …}, "dark": {…}}`, as `view --theme`
    /// takes one. The page takes it in the color modes it covers, whichever mode it opens in (see --color-mode), a theme
    /// in its URL's `?theme=` overrides it mode by mode, and a framing page's `theme` message overrides both. A seed's fonts are family names the reader already has: the page loads none. The --pr-artifact page is
    /// drawn in `github` [default: the page's own theme, projector]
    #[arg(long, value_name = "THEME", value_parser = theme_argument)]
    pub theme: Option<String>,
    /// The language images and pages are worded and formatted in, a BCP 47 locale tag (`de`, `pt-BR`): the browser
    /// draws in it, renderers are told it and a definition's catalogs say their words in it, falling back to English
    /// for any they don't have. The --html and --pr-artifact pages keep it whoever reads them, and carry only its
    /// catalogs [default: English (en-US) for images; a page follows its reader's browser]
    #[arg(long, value_name = "TAG", value_parser = locale_argument, requires = "shared")]
    pub locale: Option<String>,
    /// How the image frames the renderer's content
    #[arg(long, value_enum, default_value = "card", requires = "image")]
    pub frame: ImageFrame,
    /// Fill outside the card's rounded corners with this #rgb or #rrggbb COLOR instead of transparency, for formats without alpha such as GIF
    #[arg(long, value_name = "COLOR", value_parser = snapshot::matte, requires = "image")]
    pub matte: Option<String>,
    /// The image's width, exactly, in CSS pixels, including the card's border. Narrower content sits where its renderer puts it; wider content is scaled down to fit, on both axes, with a warning when its text may be too small to read [default: as wide as the content, up to 4000 CSS and 8192 device pixels; content that fills any width gets 1280]
    #[arg(long, requires = "image")]
    pub width: Option<u32>,
    /// The most the image's width is, in CSS pixels: it hugs the content up to this, scaling wider content down to fit. The summary bar wraps rather than hide counts
    #[arg(long, value_name = "WIDTH", requires = "image")]
    pub max_width: Option<u32>,
    /// The image's height, exactly, in CSS pixels, including the card's border: the card fills it. Taller content is scaled down to fit, the same on both axes [default: as tall as the content, up to 4096 CSS and 8192 device pixels]
    #[arg(long, requires = "image")]
    pub height: Option<u32>,
    /// The most the image's height is, in CSS pixels: it hugs the content up to this, scaling taller content down to fit
    #[arg(long, value_name = "HEIGHT", requires = "image")]
    pub max_height: Option<u32>,
    /// Device pixels per CSS pixel; 2 for high-density displays
    #[arg(long, default_value_t = 1.0, requires = "image")]
    pub scale: f64,
    /// Comparisons: the transition's progress, 0 (before) to 1 (after, the default)
    #[arg(long, value_name = "0..1", requires = "image")]
    pub progress: Option<f64>,
    /// Comparisons: how to present them [default: the renderer's default, its diff when it has one; animated with --progress]
    #[arg(long, value_enum, requires = "image")]
    pub mode: Option<ImageMode>,
    /// Open the image on a comparison's changes or on everything [default: the start of the view, a diff included]
    #[arg(long, value_enum, value_name = "WHAT", requires = "image")]
    pub focus: Option<FocusOn>,
    /// Open the image on one item, by its ID, centered with what it connects to (an unchanged item the Changes scope
    /// leaves out opens on every item, as `--focus all`)
    #[arg(long, value_name = "ID", requires = "image")]
    pub entity: Option<String>,
    /// Fit what the image opens on whole, even when its text is drawn smaller than the renderer would open at
    #[arg(long, requires = "image")]
    pub fit: bool,
    /// Comparisons: draw one side alone, with the renderer of the definition that explained the comparison
    #[arg(long, value_enum, requires = "image", conflicts_with_all = ["mode", "progress"])]
    pub side: Option<Side>,
    /// Chrome, Chromium or Edge executable. Default: PROJECTIONS_BROWSER, else found on PATH or in its usual install location
    #[arg(long, value_name = "PATH", requires = "drawing")]
    pub browser: Option<PathBuf>,
    /// Run the browser without its sandbox, which Chrome needs to start as root (in a container, say). Custom renderers
    /// from the repository then run without the browser's process isolation. Default: off, unless
    /// PROJECTIONS_BROWSER_NO_SANDBOX is 1
    #[arg(long, requires = "drawing")]
    pub browser_no_sandbox: bool,
    /// Seconds the renderer may take to finish painting; a PNG out of time is still saved, showing what it had drawn by
    /// then, and the command warns that it does and fails
    /// [default: 60, and more for large extractions]
    #[arg(long, value_name = "SECONDS", requires = "drawing")]
    pub timeout: Option<u64>,
}

/// The revision whose definition supplies the renderer an image or page draws with, when it isn't the document's own:
/// the working tree's when the command fell back to its definition, else the one `--definition-revision` names (the
/// document records only the revisions it extracted), as a commit, since the renderer is read from a commit or the
/// working tree, not a symbolic ref.
pub(super) fn renderer_revision(runner: &Runner, named: Option<&str>, working_tree: bool) -> Result<Option<String>> {
    Ok(match named {
        _ if working_tree => Some("working-tree".to_owned()),
        Some("working-tree") => Some("working-tree".to_owned()),
        Some(reference) => Some(runner.resolve(&runner.repository_root()?, reference)?),
        None => None,
    })
}

/// Draws `document` with its renderer into the new PNG `png.png`.
/// What drawing saved: a complete capture (or nothing, without --png), or an image the renderer ran out of time on
/// (`Snapshot::incomplete`), which the command saves and then fails for (`Drawn::outcome`), once its own output is out.
#[must_use]
pub(super) enum Drawn {
    Complete,
    Incomplete(PathBuf),
}

impl Drawn {
    /// The command's result for what it drew: an incomplete image fails it, so a script or CI job never takes the
    /// image for a complete capture.
    pub(super) fn outcome(self) -> Result<()> {
        match self {
            Drawn::Complete => Ok(()),
            Drawn::Incomplete(path) => Err(super::Reported(format!(
                "{} is not a complete capture: the renderer did not finish painting in time",
                path.display()
            ))
            .into()),
        }
    }

    /// What drawing this and then `next` saved: the first incomplete image, if either is.
    fn and(self, next: Drawn) -> Drawn {
        match self {
            Drawn::Complete => next,
            incomplete => incomplete,
        }
    }
}

/// Writes an image to `path`, saying it did, and that it is incomplete when it isn't a `complete` capture.
pub(super) fn save(path: &Path, png: &[u8], complete: bool) -> Result<Drawn> {
    crate::create_file(path, png)?;
    if complete {
        eprintln!("Wrote {}", path.display());
        return Ok(Drawn::Complete);
    }
    eprintln!("Wrote {} (incomplete)", path.display());
    Ok(Drawn::Incomplete(path.to_path_buf()))
}

pub(super) async fn draw(png: &Png, document: Value, runner: &Runner, source: DefinitionSource, cancel: Arc<AtomicBool>) -> Result<Drawn> {
    draw_with(png, document, runner, source, None, None, cancel).await
}

/// The notes and warnings drawing gives: each said on stderr as it comes (`projections: note: …`), and kept for
/// `--notes FILE`, which a script reads instead of stderr.
#[derive(Default)]
struct Said(Vec<Value>);

impl Said {
    fn note(&mut self, message: impl std::fmt::Display) {
        let message = message.to_string();
        eprintln!("projections: note: {message}");
        self.0.push(json!({"severity": "note", "message": message}));
    }

    fn warning(&mut self, message: impl std::fmt::Display) {
        let message = message.to_string();
        eprintln!("projections: warning: {message}");
        self.0.push(json!({"severity": "warning", "message": message}));
    }
}

/// Draws `document`, with the renderer of `definition_revision` when given, then writes what it said to `--notes FILE`:
/// whether it drew or failed, since a failure's notes can say why.
pub(super) async fn draw_with(
    png: &Png,
    document: Value,
    runner: &Runner,
    source: DefinitionSource,
    definition_revision: Option<String>,
    renderer_bundle: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
) -> Result<Drawn> {
    let mut said = Said::default();
    let drawn = drawing(
        png,
        document,
        runner,
        source,
        definition_revision,
        renderer_bundle,
        cancel,
        &mut said,
    )
    .await;
    if let Some(path) = &png.notes {
        let notes = json!({"format": "projections.notes", "version": 0, "notes": said.0});
        let written = crate::create_file(path, &serde_json::to_vec(&notes)?);
        // A failed drawing's own error says more than a notes file that couldn't be written.
        if drawn.is_ok() {
            written?;
        }
    }
    drawn
}

#[allow(clippy::too_many_arguments, reason = "draw_with's arguments, and what it said")]
async fn drawing(
    png: &Png,
    document: Value,
    runner: &Runner,
    source: DefinitionSource,
    definition_revision: Option<String>,
    renderer_bundle: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
    said: &mut Said,
) -> Result<Drawn> {
    if !png.draws() {
        return Ok(Drawn::Complete);
    }
    let override_revision = definition_revision;
    // The page shows the document as given, whichever side the image draws; the closures own what they read.
    let exported = document.clone();
    let export = {
        let (document, revision, bundle) = (document.clone(), override_revision.clone(), renderer_bundle.clone());
        let (repo, trust, theme, locale) = (runner.repo.clone(), runner.trust, png.theme.clone(), png.locale.clone());
        let color_mode = png.page_color_mode();
        move |target: html_export::Target| html_export::Request {
            document: document.clone(),
            repo: repo.clone(),
            trust,
            definition: source,
            definition_revision: revision.clone(),
            renderer_bundle: bundle.clone(),
            withhold: None,
            theme: theme.clone(),
            color_mode,
            locale: locale.clone(),
            target,
        }
    };
    if let Some(path) = &png.html {
        export_html(path, html_export::export(&export(html_export::Target::File))?, said)?;
    }
    if let Some(path) = &png.pr_artifact {
        let page = |withhold: Option<String>| html_export::Request {
            withhold,
            ..export(html_export::Target::PrArtifact(html_export::PrArtifact::of(
                &exported,
                !png.no_pr_artifact_art,
            )))
        };
        let (exported, without_custom) = html_export::pr_artifact_page(page)?;
        let bytes = export_html(path, exported, said)?;
        if let Some(warning) = html_export::pr_artifact_warning(path, bytes, without_custom) {
            said.warning(warning);
        }
    }
    if png.png.is_none() && !png.plays() {
        return Ok(Drawn::Complete);
    }
    let timeout = png.timeout.map_or_else(|| snapshot::paint_timeout(&document), Duration::from_secs);
    check_drawing(png, document["format"] == "projections.comparison")?;
    let (document, definition_revision) = match png.side {
        Some(side) => snapshot::side(&document, matches!(side, Side::After), source)?,
        None => (document, None),
    };
    let definition_revision = override_revision.or(definition_revision);
    // Kept until drawing ends: embedded assets are extracted to a temporary directory this owns.
    let inspector = assets::inspector_assets()?;
    let request = snapshot::Request {
        document,
        definition_revision,
        renderer_bundle,
        custom_renderer: snapshot::CustomRenderer::Defined,
        repo: runner.repo.clone(),
        trust: runner.trust,
        definition: source,
        assets: inspector.path.clone(),
        mode: png.mode.map(|mode| match mode {
            ImageMode::Animated => snapshot::Mode::Animated,
            ImageMode::SideBySide => snapshot::Mode::SideBySide,
            ImageMode::Diff => snapshot::Mode::Diff,
        }),
        progress: png.progress,
        focus: png.focus(),
        color_mode: png.color_modes()[0].snapshot(),
        page_theme: png.theme.clone(),
        locale: png.locale.clone(),
        fitted: true,
        frame: match png.frame {
            ImageFrame::Card => snapshot::Frame::Card,
            ImageFrame::None => snapshot::Frame::None,
        },
        matte: png.matte.clone(),
        size: png.size()?,
        scale: png.scale,
        browser: browser::find(png.browser.as_deref())?,
        transport: browser::Transport::default(),
        sandbox: browser::Sandbox::chosen(png.browser_no_sandbox),
        timeout,
        cancel,
    };
    if png.plays() {
        let also: Vec<snapshot::ColorMode> = png.color_modes()[1..].iter().map(|mode| mode.snapshot()).collect();
        let recording = snapshot::record(request, 1000.0 / png.fps, &also).await?;
        for notice in &recording.notices {
            said.note(crate::render::printable_lines(notice));
        }
        for warning in &recording.warnings {
            said.warning(crate::render::printable_lines(warning));
        }
        let recorded = std::iter::once(recording.frames).chain(recording.others);
        let directories = png.themed(png.frames.as_deref());
        let animations = png.themed(png.apng.as_deref());
        for (index, frames) in recorded.enumerate() {
            if let Some((_, directory)) = directories.get(index) {
                write_frames(directory, &frames)?;
                eprintln!("Wrote {} frames to {}", frames.len(), directory.display());
            }
            if let Some((_, path)) = animations.get(index) {
                write_apng(path.clone(), frames).await?;
            }
        }
        return Ok(Drawn::Complete);
    }
    let images = png.images();
    let also: Vec<snapshot::ColorMode> = images[1..].iter().map(|(mode, _)| mode.snapshot()).collect();
    let rendered = snapshot::render_color_modes(request, &also, &browser::Pool::single_use()).await?;
    // Every color mode's image has the first's notices and warnings: only what differs is said again.
    let (first, _) = rendered.split_first().expect("an image for each color mode");
    for notice in &first.notices {
        said.note(crate::render::printable_lines(notice));
    }
    for warning in &first.warnings {
        said.warning(crate::render::printable_lines(warning));
    }
    let mut drawn = Drawn::Complete;
    for ((_, path), image) in images.iter().zip(&rendered) {
        for notice in image.notices.iter().filter(|notice| !first.notices.contains(notice)) {
            said.note(crate::render::printable_lines(notice));
        }
        if let Some(incomplete) = &image.incomplete {
            said.warning(crate::render::printable_lines(incomplete));
        }
        drawn = drawn.and(save(path, &image.png, image.incomplete.is_none())?);
    }
    Ok(drawn)
}

/// Writes the HTML export `exported` to the new file `path`, saying how large it is; returns its size.
fn export_html(path: &Path, exported: html_export::Exported, said: &mut Said) -> Result<usize> {
    crate::create_file(path, &exported.html)?;
    let bytes = exported.html.len();
    for notice in &exported.notices {
        said.note(crate::render::printable_lines(notice));
    }
    if bytes > html_export::LARGE_BYTES {
        said.warning(format!(
            "{} is {}, which a browser may be slow to open",
            path.display(),
            html_export::size(bytes)
        ));
    }
    eprintln!("Wrote {} ({})", path.display(), html_export::size(bytes));
    Ok(bytes)
}

/// Writes recorded frames into the new `directory`: `000.png`, `001.png` … and `frames.json`.
fn write_frames(directory: &Path, frames: &[snapshot::PlaybackFrame]) -> Result<()> {
    std::fs::create_dir(directory).with_context(|| format!("Cannot create {}", directory.display()))?;
    let width = frames.len().saturating_sub(1).to_string().len().max(3);
    let mut listed = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        let file = format!("{index:0width$}.png");
        crate::create_file(&directory.join(&file), &frame.png)?;
        listed.push(json!({
            "file": file,
            "progress": frame.progress,
            "direction": frame.direction,
            "durationMs": (frame.duration_ms * 1000.0).round() / 1000.0,
        }));
    }
    let manifest = serde_json::to_vec_pretty(&json!({"frames": listed}))?;
    crate::create_file(&directory.join("frames.json"), &manifest)
}

/// Writes recorded frames to the new animated PNG `path`, saying how many frames and bytes it holds.
async fn write_apng(path: PathBuf, frames: Vec<snapshot::PlaybackFrame>) -> Result<()> {
    let recorded = frames.len();
    let animation = tokio::task::spawn_blocking(move || {
        let frames: Vec<_> = frames
            .iter()
            .map(|frame| apng::Frame {
                png: &frame.png,
                duration_ms: frame.duration_ms,
            })
            .collect();
        apng::encode(&frames, apng::FOREVER)
    })
    .await
    .context("Animated PNG encoding task failed")??;
    crate::create_file(&path, &animation.bytes)?;
    eprintln!(
        "Wrote {} ({} frames of {recorded} recorded, {})",
        path.display(),
        animation.frames,
        html_export::size(animation.bytes.len())
    );
    Ok(())
}

/// Fails when the image options are out of range or don't apply.
fn check_drawing(png: &Png, comparison: bool) -> Result<()> {
    snapshot::validate_settings(png.size()?, png.scale, png.progress, Duration::from_secs(png.timeout.unwrap_or(60)))?;
    ensure!(
        comparison || (png.mode.is_none() && png.progress.is_none() && png.side.is_none() && !png.plays()),
        "--mode, --progress, --side, --frames and --apng apply to comparisons"
    );
    ensure!(
        !png.plays() || matches!(png.mode, None | Some(ImageMode::Animated)),
        "--frames and --apng draw the animated playback, not --mode side-by-side or diff"
    );
    ensure!(
        png.fps.is_finite() && (1.0..=60.0).contains(&png.fps),
        "--fps must be between 1 and 60"
    );
    ensure!(
        comparison || !matches!(png.focus, Some(FocusOn::Changes)),
        "--focus changes applies to comparisons"
    );
    ensure!(
        png.matte.is_none() || png.frame == ImageFrame::Card,
        "--matte fills the corners of --frame card"
    );
    Ok(())
}

/// Fails before any extraction when `--png` can't be written or drawn.
/// `comparison` is unknown for a saved document until it is read.
pub(super) fn ready_to_draw(png: &Png, comparison: Option<bool>) -> Result<()> {
    png.check_theme()?;
    // Checked for the --html page too, which opens in the one mode given.
    let modes = png.color_modes();
    ensure!(
        modes.len() == 1 || (modes.len() == 2 && modes[0] != modes[1]),
        "--color-mode names light or dark, or both once each"
    );
    pages::ready(png)?;
    let images: Vec<PathBuf> = [png.png.as_deref(), png.frames.as_deref(), png.apng.as_deref()]
        .into_iter()
        .flat_map(|path| png.themed(path))
        .map(|(_, path)| path)
        .collect();
    if images.is_empty() {
        return Ok(());
    }
    png.size()?;
    ensure!(
        png.frames.is_none() || png.frames != png.apng,
        "--frames and --apng need different paths"
    );
    if let Some(comparison) = comparison {
        check_drawing(png, comparison)?;
    }
    for path in &images {
        ensure!(
            std::fs::symlink_metadata(path).is_err(),
            "{} already exists; images never overwrite files",
            path.display()
        );
    }
    browser::find(png.browser.as_deref())?;
    Ok(())
}
