//! Saved documents in the viewer: `open_projection` with `document` shows a
//! saved comparison or extraction instead of the repository's revisions. Each
//! document a viewer shows gets its own offline service (no repository, no
//! extractor or comparator runs), which its page reads under
//! `TOKEN/documents/KEY/`. A custom renderer comes from its built bundle in a
//! projections folder (see [`crate::document_renderer`]) and runs in the same
//! sandboxed frame, under the same policy, as any renderer.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rand::RngCore;
use serde_json::Value;

use super::{
    NamedView, Shared,
    state::{Chooser, Shown, Sides, ViewState},
};
use crate::{document_renderer, service::Service};

/// The inputs a document replaces: it is its own projection and revisions.
const REPLACED: [&str; 5] = ["projection", "before", "after", "choice", "scenario"];

/// A saved document a viewer shows, and the service its page reads it from.
pub struct Opened {
    /// Its page's path segment, `TOKEN/documents/KEY/`: random, and new each time it is opened.
    pub key: String,
    pub path: PathBuf,
    /// The projections folder asked for, if any; [`Opened::bundle`] says where the renderer came from.
    pub projections: Option<PathBuf>,
    /// The built bundle of its custom renderer; none for a built-in renderer.
    pub bundle: Option<PathBuf>,
    pub document: Value,
    pub service: Arc<Service>,
}

impl Opened {
    /// What the viewer shows for it: its projection and revisions, in words.
    fn shown(&self, input: &Value, chooser: Chooser) -> Shown {
        let definition = document_renderer::definition(&self.document);
        let projection = document_renderer::projection(&self.document).to_owned();
        let comparison = self.document["format"] == "projections.comparison";
        let (before, after) = if comparison {
            (Some(revision(&self.document["before"])), revision(&self.document["after"]))
        } else {
            (None, revision(&self.document))
        };
        let sides = Sides {
            before: before.as_deref().map(revision_words),
            after: revision_words(&after),
        };
        Shown {
            title: definition["title"].as_str().unwrap_or(&projection).to_owned(),
            projection,
            choice: None,
            compared: if comparison { "Saved comparison" } else { "Saved extraction" }.to_owned(),
            before,
            after,
            sides: Some(sides),
            mode: input["mode"].as_str().map(str::to_owned),
            selection: input["entity"].as_str().map(str::to_owned),
            scenario: None,
            chosen_by: chooser,
        }
    }

    /// Where its renderer comes from, in words.
    pub fn renderer_words(&self) -> String {
        let definition = document_renderer::definition(&self.document);
        match (&self.bundle, document_renderer::bundle(&self.document)) {
            (Some(directory), Some(bundle)) => format!("the custom renderer {bundle}, built in {}", directory.display()),
            _ => format!(
                "the built-in renderer {}",
                definition["renderer"].as_str().unwrap_or("for its schema")
            ),
        }
    }
}

/// An extraction's revision: its commit, or `working-tree`.
fn revision(extraction: &Value) -> String {
    let revision = &extraction["provenance"]["revision"];
    match revision["commit"].as_str() {
        Some(commit) if revision["kind"] != "working-tree" && commit.len() >= 8 && commit.is_ascii() => commit.to_owned(),
        _ => "working-tree".to_owned(),
    }
}

/// A revision as the header names it: a short commit, or "Working tree".
fn revision_words(revision: &str) -> String {
    if revision == "working-tree" {
        "Working tree".to_owned()
    } else {
        revision.chars().take(7).collect()
    }
}

/// A path an input gives, relative to `base` unless absolute.
fn resolve(base: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() { path.to_path_buf() } else { base.join(path) }
}

/// Reads, checks and serves the document at `path`, with its renderer from `projections` (or the folder beside it).
pub async fn open(path: PathBuf, projections: Option<PathBuf>, assets: PathBuf) -> Result<Opened, String> {
    let (path, document, bundle) = {
        let projections = projections.clone();
        tokio::task::spawn_blocking(move || {
            let read = crate::artifact::read_document(&path).map_err(|error| format!("Can't show {}: {error:#}", path.display()))?;
            let bundle = document_renderer::locate(&read, Some(&path), projections.as_deref()).map_err(|error| format!("{error:#}"))?;
            Ok::<_, String>((std::path::absolute(&path).unwrap_or(path), read, bundle))
        })
        .await
        .map_err(|error| error.to_string())??
    };
    let directory = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let options = crate::service::InspectorOptions::offline(directory, document.clone(), bundle.clone(), assets);
    let service = Service::new(options).await.map_err(|error| format!("{error:#}"))?;
    let mut key = [0u8; 16];
    rand::rng().fill_bytes(&mut key);
    Ok(Opened {
        key: key.iter().map(|byte| format!("{byte:02x}")).collect(),
        path,
        projections,
        bundle,
        document,
        service: Arc::new(service),
    })
}

/// `open_projection` with `document`: shows the saved document in `view`. A relative path (and `projections`) is the
/// repository's, or the viewer's directory outside one.
pub(super) async fn show(shared: &Shared, view: &NamedView, input: &Value, chooser: Chooser) -> Result<ViewState, String> {
    if let Some(key) = REPLACED.iter().find(|key| !input[**key].is_null()) {
        return Err(format!(
            "A document is its own projection and revisions: give document or {key}, not both"
        ));
    }
    let base = shared.service.repository().to_path_buf();
    let path = resolve(&base, input["document"].as_str().unwrap_or_default());
    let projections = input["projections"].as_str().map(|folder| resolve(&base, folder));
    let opened = open(path, projections, shared.service.assets().to_path_buf()).await?;
    present(shared, view, opened, input, chooser);
    Ok(view.state.borrow().clone())
}

/// Shows `opened` in `view`, replacing what it showed.
fn present(shared: &Shared, view: &NamedView, opened: Opened, input: &Value, chooser: Chooser) {
    shared.touch();
    let shown = opened.shown(input, chooser);
    let key = opened.key.clone();
    let previous = view.live_projection();
    view.replace_document(Some(Arc::new(opened)));
    view.state.send_modify(|state| state.show_document(shown, key));
    shared.shown.send_modify(|version| *version += 1);
    // A live projection it showed before keeps no renderer build running for it.
    if let (Some(builds), Some(previous)) = (shared.service.renderer_builds(), previous)
        && !shared.views.shown_elsewhere(&previous, &view.name)
    {
        builds.stop(&previous);
    }
}

/// `open_projection` that names nothing to show, for a viewer that shows a document (a canvas reopening its viewer):
/// it keeps showing it, in the mode and with the selection the input names, if any.
pub(super) fn keep(view: &NamedView, input: &Value) -> Option<ViewState> {
    let what = ["projection", "choice", "before", "after", "scenario", "document", "projections"];
    if view.document().is_none() || what.iter().any(|key| !input[*key].is_null()) {
        return None;
    }
    let (mode, entity) = (input["mode"].as_str(), input["entity"].as_str());
    if mode.is_some() || entity.is_some() {
        view.state.send_modify(|state| {
            state.generation += 1;
            state.reported_by = None;
            if let Some(mode) = mode {
                state.mode = Some(mode.to_owned());
            }
            if let Some(entity) = entity {
                state.selection = Some(entity.to_owned());
            }
        });
    }
    Some(view.state.borrow().clone())
}

/// `refresh` of a viewer that shows a document: reads it (and its renderer) again, keeping its mode and selection.
pub(super) async fn reopen(shared: &Shared, view: &NamedView) -> Result<(), String> {
    let Some(shown) = view.document() else {
        return Ok(());
    };
    let opened = open(shown.path.clone(), shown.projections.clone(), shared.service.assets().to_path_buf()).await?;
    let state = view.state.borrow().clone();
    let input = serde_json::json!({"mode": state.mode, "entity": state.selection});
    present(shared, view, opened, &input, state.chosen_by);
    Ok(())
}
