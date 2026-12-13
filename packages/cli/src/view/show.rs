//! `open_projection`: resolves its input against the repository and shows it.

use serde_json::Value;

use super::{
    NamedView, Shared, get,
    state::{self, Chooser, Shown, ViewState},
};
use crate::service::Service;

/// What a shown pair is: its choice, before and after, its name, and its description.
struct Pair {
    choice: Option<String>,
    before: Option<String>,
    after: String,
    compared: String,
    description: Value,
}

/// Resolves `open_projection`'s input against the repository and shows it in `view`, as `chooser` chose it.
pub(super) async fn show(shared: &Shared, view: &NamedView, input: &Value, chooser: Chooser) -> Result<ViewState, String> {
    if input["document"].is_string() {
        return super::documents::show(shared, view, input, chooser).await;
    }
    if let Some(kept) = super::documents::keep(view, input) {
        shared.touch();
        return Ok(kept);
    }
    if input["projections"].is_string() {
        return Err("projections names the folder that holds a saved document's renderer: give it with document".to_owned());
    }
    shared.touch();
    let service = &shared.service;
    if service.offline() {
        return Err(
            "There is no repository here, so this viewer shows saved documents only: give document, a saved comparison or extraction"
                .to_owned(),
        );
    }
    let mut current = view.state.borrow().clone();
    // A document it showed is no projection of the repository's: what it showed doesn't carry over.
    if current.document.is_some() {
        current = ViewState::default();
    }
    let definitions = get(service, "/api/definitions?ref=working-tree").await?;
    let listed: Vec<&Value> = definitions["definitions"].as_array().into_iter().flatten().collect();
    let projection = projection(input, &current, &listed)?;
    let definition = listed
        .iter()
        .find(|item| item["id"] == projection.as_str())
        .ok_or_else(|| format!("The working tree defines no projection {projection} (list_projections lists them)"))?;
    let title = definition["title"].as_str().unwrap_or(&projection).to_owned();
    let Pair {
        choice,
        before,
        after,
        compared,
        description,
    } = pair(service, input, &current, &projection).await?;
    if let Some(scenario) = input["scenario"].as_str() {
        check_scenario(service, &projection, scenario).await?;
    }
    let shown = Shown {
        projection,
        title,
        choice,
        before,
        after,
        compared,
        description,
        mode: input["mode"].as_str().map(str::to_owned),
        selection: input["entity"].as_str().map(str::to_owned),
        scenario: input["scenario"].as_str().map(str::to_owned),
        chosen_by: chooser,
    };
    let previous = current.projection.filter(|id| *id != shown.projection);
    let projection = shown.projection.clone();
    view.replace_document(None);
    view.state.send_modify(|state| state.show(shown));
    shared.shown.send_modify(|version| *version += 1);
    // Its custom renderer builds while a viewer shows it.
    if let Some(builds) = shared.service.renderer_builds() {
        if let Some(previous) = previous.filter(|previous| !shared.views.shown_elsewhere(previous, &view.name)) {
            builds.stop(&previous);
        }
        let _ = builds.event(&projection, definition, "opened");
    }
    Ok(view.state.borrow().clone())
}

/// The person chose another projection in a page's title menu: the viewer shows it, comparing what it compared.
pub(super) async fn choose(shared: &Shared, view: &NamedView, projection: &str) -> Result<ViewState, String> {
    show(shared, view, &serde_json::json!({"projection": projection}), Chooser::Person).await
}

/// The projection the input names, else the one shown, else the repository's only one.
fn projection(input: &Value, current: &ViewState, listed: &[&Value]) -> Result<String, String> {
    match input["projection"].as_str().or(current.projection.as_deref()) {
        Some(id) => Ok(id.to_owned()),
        None => match listed {
            [only] => Ok(only["id"].as_str().unwrap_or_default().to_owned()),
            [] => Err("This repository defines no projections yet: find the built-in ones that apply with projections explore, or make one with projections init <id>".to_owned()),
            _ => Err(format!(
                "Name a projection: this repository defines {}",
                listed.iter().filter_map(|item| item["id"].as_str()).collect::<Vec<_>>().join(", ")
            )),
        },
    }
}

/// The pair to show, described ([`crate::history::describe`]): the input's revisions, its choice, the one shown, or
/// the one the repository suggests reviewing.
async fn pair(service: &Service, input: &Value, current: &ViewState, projection: &str) -> Result<Pair, String> {
    let (before, after) = (input["before"].as_str(), input["after"].as_str());
    let mut query = vec![("projection", projection.to_owned())];
    if before.is_some() || after.is_some() {
        query.extend(before.map(|before| ("before", before.to_owned())));
        query.push(("after", after.unwrap_or("working-tree").to_owned()));
    } else if let Some(choice) = input["choice"].as_str() {
        if !state::CHOICES.contains(&choice) && !choice.starts_with("bookmark:") {
            return Err(format!(
                "Unknown choice {choice}: use {}, or bookmark:<id>",
                state::CHOICES.join(", ")
            ));
        }
        query.push(("choice", choice.to_owned()));
    } else if current.projection.is_some() && current.after.is_some() {
        query.extend(shown_query(current));
    }
    query.extend(current.definition_revision.clone().map(|revision| ("definitionRevision", revision)));
    query.extend(input["scenario"].as_str().map(|scenario| ("scenario", scenario.to_owned())));
    let query: Vec<String> = query.iter().map(|(key, value)| format!("{key}={}", encode(value))).collect();
    let description = get(service, &format!("/api/view?{}", query.join("&"))).await?;
    if let Some(requested) = description.get("requested") {
        return Err(format!(
            "{} doesn't apply here: {}",
            requested["name"].as_str().unwrap_or_default(),
            requested["reason"].as_str().unwrap_or_default()
        ));
    }
    for side in [&description["before"], &description["after"]] {
        if side["ref"].is_string() && side["ref"] != "working-tree" && side["commit"].is_null() {
            return Err(format!("Unknown Git revision {}", side["ref"].as_str().unwrap_or_default()));
        }
    }
    let choice = description["choice"]["id"].as_str().filter(|id| *id != "custom").map(str::to_owned);
    Ok(Pair {
        choice,
        before: description["pair"]["before"].as_str().map(str::to_owned),
        after: description["pair"]["after"].as_str().unwrap_or("working-tree").to_owned(),
        compared: description["choice"]["name"].as_str().unwrap_or_default().to_owned(),
        description,
    })
}

/// What a view shows, to describe again: its choice naming the same pair.
fn shown_query(current: &ViewState) -> Vec<(&'static str, String)> {
    let mut query: Vec<(&'static str, String)> = current.choice.clone().map(|choice| ("choice", choice)).into_iter().collect();
    query.extend(current.before.clone().map(|before| ("before", before)));
    query.extend(current.after.clone().map(|after| ("after", after)));
    query.push(("hold", "true".to_owned()));
    query
}

/// Describes what `view` shows again, as the repository stands now (a commit moves `HEAD`, edits change the counts and
/// the definition's), keeping its pair; pages see the new description. Nothing for a saved document, or nothing shown.
pub(super) async fn redescribe(shared: &Shared, view: &NamedView) {
    let current = view.state.borrow().clone();
    let Some(projection) = current
        .projection
        .clone()
        .filter(|_| current.document.is_none() && current.after.is_some())
    else {
        return;
    };
    let mut query = vec![("projection", projection)];
    query.extend(shown_query(&current));
    query.extend(current.definition_revision.clone().map(|revision| ("definitionRevision", revision)));
    query.extend(current.scenario.clone().map(|scenario| ("scenario", scenario)));
    let query: Vec<String> = query.iter().map(|(key, value)| format!("{key}={}", encode(value))).collect();
    let Ok(description) = get(&shared.service, &format!("/api/view?{}", query.join("&"))).await else {
        return;
    };
    view.state.send_if_modified(|state| {
        // Only the view it described: another show (of another projection, scenario or definition, perhaps with the
        // same revisions) replaced it meanwhile.
        if !state.shows_the_same(&current) || state.description == description {
            return false;
        }
        state.description = description;
        state.generation += 1;
        state.reported_by = None;
        true
    });
}

async fn check_scenario(service: &Service, projection: &str, scenario: &str) -> Result<(), String> {
    let scenarios = get(service, &format!("/api/scenarios?projection={}", encode(projection))).await?;
    if scenarios["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|item| item["id"] == scenario)
    {
        Ok(())
    } else {
        Err(format!("The projection {projection} has no scenario {scenario}"))
    }
}

/// A query component, percent-encoded.
pub(super) fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
