//! The stills `--pr-artifact` draws for its page.

use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use serde_json::Value;

use super::{Png, Theme};
use crate::{
    assets, browser, html_export,
    runtime::{DefinitionSource, Runner},
    snapshot,
};

/// The stills a pull request artifact's page shows while its view loads, and wherever its scripts can't run: the
/// document drawn light and dark in GitHub's look, the renderer's content alone, as the page's view will draw it.
/// Without a browser to draw them, the page has none, with a warning.
pub(super) async fn pr_artifact_pictures(
    png: &Png,
    document: &Value,
    runner: &Runner,
    source: DefinitionSource,
    definition_revision: Option<String>,
    renderer_bundle: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
) -> Vec<(&'static str, Vec<u8>)> {
    let drawn = async {
        let inspector = assets::inspector_assets()?;
        let request = snapshot::Request {
            document: document.clone(),
            definition_revision,
            renderer_bundle,
            repo: runner.repo.clone(),
            trust: runner.trust,
            definition: source,
            assets: inspector.path.clone(),
            mode: None,
            progress: None,
            focus: snapshot::Focus::default(),
            theme: snapshot::Theme::Light,
            look: snapshot::Look::Github,
            frame: snapshot::Frame::None,
            matte: None,
            size: snapshot::Size::exact(html_export::STILL_WIDTH, html_export::STILL_HEIGHT),
            scale: html_export::STILL_SCALE,
            browser: browser::find(png.browser.as_deref())?,
            transport: browser::Transport::default(),
            sandbox: browser::Sandbox::chosen(png.browser_no_sandbox),
            timeout: png.timeout.map_or_else(|| snapshot::paint_timeout(document), Duration::from_secs),
            cancel,
        };
        snapshot::render_themes(request, &[snapshot::Theme::Dark], &browser::Pool::single_use()).await
    };
    match drawn.await {
        Ok(stills) => [Theme::Light, Theme::Dark]
            .iter()
            .zip(stills)
            .map(|(theme, still)| (theme.name(), still.png))
            .collect(),
        Err(error) => {
            eprintln!("projections: warning: The pull request artifact has no still images: {error:#}");
            Vec::new()
        }
    }
}
