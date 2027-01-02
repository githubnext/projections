//! The `azure-what-if` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/azure`, over the resources the containment stage draws. With the `scripts` feature.
//!
//! The module exports `azure`: the stage names (`azure.CONTAINMENT` is [`STAGE_CONTAINMENT`], and so on), a factory
//! for each stage (`azure.resources(secret_words = ["pin"])`) and `azure.defaults(options)`, the built-in's pipeline. A
//! script's stage goes after the containment stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the
//! resources, their values with the properties that hold a secret already replaced, and the relationships drawn so far,
//! the references included; sets values of its own; removes a resource with what it contains and every relationship to
//! them, which the later stages then leave out too; adds entities and relationships; and reports warnings. Which
//! properties hold a secret is data a script gives the resources stage, never code that runs while the payloads are
//! read.

// `azure.what_if` takes each of the built-in's inputs by name, and `starlark_module` expands it outside its item.
#![expect(clippy::too_many_arguments, reason = "azure.what_if takes each of the built-in's inputs by name")]

use crate::pipeline::{
    Pipeline, STAGE_CONTAINMENT, STAGE_DEPENDENCIES, STAGE_REFERENCES, STAGE_RESOURCES, STAGE_WHAT_IF, Stage, containment, dependencies,
    references_stage, resources, what_if,
};
use crate::{Database, Options, Secrets, WhatIf, back_references, extract, options, reference_edges};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, UNNAMESPACED, builtin_stage, compose, new_pipeline, runs_as_defined,
    to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/azure";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `azure-what-if` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "azure",
    version: SCRIPT_VERSION,
    members: azure_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `azure-what-if`.
const RULES: GraphRules = GraphRules {
    noun: "resource",
    drawn_by: STAGE_CONTAINMENT,
    drawn_from: "the what-if result",
    // What what-if says of a resource where it says it: what the deployment does to it (omitted for one it leaves
    // alone), whether it's managed, why it can't say, what changes and the values it leaves.
    drawn_values: &["action", "managed", "unsupportedReason", "changedProperties", "values"],
    // Azure resource IDs, which have no namespace of their own: a script's own IDs have one, so none is a resource
    // another revision lists.
    // And the relationships the containment, references and dependencies stages draw, which share the items' IDs: an
    // entity a script adds before a later stage draws one would take its ID.
    drawn_ids: &[UNNAMESPACED, "contains:", "references:"],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes, of the what-if result the definition names at the revision `cx` examines: as
/// [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its
/// stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let options = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&options), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the containment stage has no entities to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let draws = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_CONTAINMENT);
        made_stages.push(made(stage, &runtime, drawn, &recorded, &options)?);
        drawn |= draws;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    match &options.what_if {
        WhatIf::Json { what_if, template } => json!({"whatIfJsonPath": what_if, "templateJsonPath": template}),
        WhatIf::Native(native) => json!({
            "azPath": native.az,
            "templateFile": native.template_file,
            "scope": native.scope,
            "resourceGroup": native.resource_group,
            "mode": native.mode,
            "location": native.location,
            "managementGroupId": native.management_group_id,
            "subscription": native.subscription,
            "parameters": native.parameters,
        }),
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context ([`run_script`]). `drawn` says whether the containment stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, defined: &Options) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                run_script(database, |entities, relationships| {
                    if drawn {
                        recorded.record(entities);
                    }
                    let host = GraphHost {
                        entities,
                        relationships,
                        runtime: &runtime,
                        stage: &stage,
                        drawn,
                        rules: &RULES,
                        recorded: Some(&recorded),
                        lookup: &projections_extractor_starlark::Lookup::default(),
                    };
                    host.run(&run)
                })
            }))
        }
    }
}

/// Runs `script` over `database` lent as lists: its entities, and its relationships with the references drawn so far
/// after them, one edge per ID: a reference whose ID a relationship already has is drawn as that relationship (the
/// first drawn), so the script sees it once. Then takes back what the script leaves: each reference it keeps stays a
/// reference (so a later dependencies stage still marks it), as does one it didn't see while both its ends remain; each
/// relationship it had or adds is drawn; and a resource whose drawn entity it removed is left out of the resources, so
/// the later stages draw nothing to it.
fn run_script(database: &mut Database, script: impl FnOnce(&mut Vec<Json>, &mut Vec<Json>) -> Result<()>) -> Result<()> {
    let before: BTreeSet<String> = database.entities.keys().cloned().collect();
    let mut entities: Vec<Json> = std::mem::take(&mut database.entities).into_values().collect();
    let existing = std::mem::take(&mut database.relationships);
    let drawn_ids: BTreeSet<&str> = existing.iter().filter_map(|edge| edge["id"].as_str()).collect();
    let (views, hidden): (Vec<Json>, Vec<Json>) = reference_edges(&database.references)
        .into_iter()
        .partition(|view| !view["id"].as_str().is_some_and(|id| drawn_ids.contains(id)));
    let mut relationships = existing.clone();
    relationships.extend(views.iter().cloned());
    let ran = script(&mut entities, &mut relationships);
    database.entities = entities
        .into_iter()
        .map(|entity| (entity["id"].as_str().unwrap_or_default().to_owned(), entity))
        .collect();
    // The context only removes and appends: what's left is some of the relationships, then some of the references'
    // views, then what the script added.
    let mut kept = reconcile(relationships, &existing, &views, &mut database.relationships);
    let present = |name: &str, edge: &Json| edge[name].as_str().is_some_and(|id| database.entities.contains_key(id));
    for edge in hidden.iter().filter(|edge| present("from", edge) && present("to", edge)) {
        let end = |name: &str| edge[name].as_str().unwrap_or_default().to_owned();
        kept.insert((end("from"), end("to")));
    }
    database.references.retain(|pair, _| kept.contains(pair));
    let entities = &database.entities;
    database
        .resources
        .retain(|key, _| !before.contains(key) || entities.contains_key(key));
    ran
}

/// The pairs of the references whose views `left` keeps, the rest of `left` (what was in `existing`, and what the
/// script added) pushed onto `drawn`. `left` is `existing` then `views`, each with some left out, then what was added:
/// each edge is matched to where it came from by its JSON, the existing ones before the views, so a view is told from
/// a relationship with its ID in one pass.
fn reconcile(left: Vec<Json>, existing: &[Json], views: &[Json], drawn: &mut Vec<Json>) -> BTreeSet<(String, String)> {
    let mut origins: HashMap<String, VecDeque<bool>> = HashMap::new();
    for (edge, view) in existing
        .iter()
        .map(|edge| (edge, false))
        .chain(views.iter().map(|edge| (edge, true)))
    {
        origins.entry(edge.to_string()).or_default().push_back(view);
    }
    let mut kept = BTreeSet::new();
    for edge in left {
        let view = origins.get_mut(&edge.to_string()).and_then(VecDeque::pop_front);
        if view == Some(true) {
            let end = |name: &str| edge[name].as_str().unwrap_or_default().to_owned();
            kept.insert((end("from"), end("to")));
        } else {
            drawn.push(edge);
        }
    }
    kept
}

/// The names `given[name]` lists, each a nonempty string.
fn names(given: &Json, name: &str) -> Result<Vec<String>> {
    let mut listed = vec![];
    for value in given[name].as_array().into_iter().flatten() {
        let Some(text) = value.as_str().filter(|text| !text.is_empty()) else {
            bail!("{name} lists nonempty strings");
        };
        listed.push(text.to_owned());
    }
    Ok(listed)
}

/// The resources stage with the built-in's rules and `given`'s additions: lower-case secret words and identifier
/// endings, and the back-reference properties to leave out.
fn resources_stage(given: &Json) -> Result<Stage> {
    let mut secrets = Secrets::default();
    secrets
        .words
        .extend(names(given, "secretWords")?.into_iter().map(|word| word.to_lowercase()));
    secrets
        .identifiers
        .extend(names(given, "identifiers")?.into_iter().map(|ending| ending.to_lowercase()));
    let mut back = back_references();
    back.extend(names(given, "backReferences")?);
    Ok(resources(secrets, back))
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options: one that runs `az` runs
/// it only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_WHAT_IF => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.what_if, WhatIf::Native(_));
            runs_as_defined(STAGE_WHAT_IF, "az deployment what-if", runs, options.what_if == defined.what_if)?;
            what_if(options.what_if)
        }
        STAGE_RESOURCES => resources_stage(given)?,
        STAGE_CONTAINMENT => containment(),
        STAGE_REFERENCES => {
            let mut back = back_references();
            back.extend(names(given, "backReferences")?);
            references_stage(back)
        }
        STAGE_DEPENDENCIES => dependencies(),
        _ => bail!("azure-what-if has no stage named {name}"),
    })
}

/// The what-if stage with `given`, its part of the options, checked as the inputs of the same names are, so a factory
/// given what the definition couldn't hold fails at the script's line.
fn what_if_stage<'v>(heap: Heap<'v>, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{STAGE_WHAT_IF}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, STAGE_WHAT_IF, given))
}

/// The stage `name` with `given`, its lists checked, so a factory given a bad one fails at the script's line.
fn listed_stage<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    for list in ["secretWords", "identifiers", "backReferences"] {
        names(&given, list).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    }
    Ok(builtin_stage(heap, name, given))
}

/// The members of `azure`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn azure_module(builder: &mut GlobalsBuilder) {
    const WHAT_IF: &str = STAGE_WHAT_IF;
    const RESOURCES: &str = STAGE_RESOURCES;
    const CONTAINMENT: &str = STAGE_CONTAINMENT;
    const REFERENCES: &str = STAGE_REFERENCES;
    const DEPENDENCIES: &str = STAGE_DEPENDENCIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the what-if stage given `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            what_if_stage(heap, options)?,
            builtin_stage(heap, STAGE_RESOURCES, json!({})),
            builtin_stage(heap, STAGE_CONTAINMENT, json!({})),
            builtin_stage(heap, STAGE_REFERENCES, json!({})),
            builtin_stage(heap, STAGE_DEPENDENCIES, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The what-if stage: the what-if result `path` holds (with the compiled template `template`), else what the Azure
    /// CLI (`az`) predicts for the template `template_file` at `scope` (`group`, `sub`, `mg` or `tenant`) with the
    /// options that scope takes and `parameters`.
    fn what_if<'v>(
        #[starlark(require = named, default = NoneOr::None)] path: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] template: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] az: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] template_file: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] scope: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] resource_group: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] mode: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] location: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] management_group_id: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] subscription: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] parameters: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "whatIfJsonPath": path.into_option(),
            "templateJsonPath": template.into_option(),
            "azPath": az.into_option(),
            "templateFile": template_file.into_option(),
            "scope": scope.into_option(),
            "resourceGroup": resource_group.into_option(),
            "mode": mode.into_option(),
            "location": location.into_option(),
            "managementGroupId": management_group_id.into_option(),
            "subscription": subscription.into_option(),
            "parameters": parameters.into_option().map(|list| list.items),
        });
        what_if_stage(heap, given)
    }

    /// The resources stage: each resource the changes leave, and those they delete, with the properties that hold a
    /// secret replaced: those the built-in's words say do, besides those whose name contains one of `secret_words`, but
    /// not one ending in one of `identifiers`; and the back-reference properties, besides `back_references`, left out.
    fn resources<'v>(
        #[starlark(require = named, default = UnpackList::default())] secret_words: UnpackList<String>,
        #[starlark(require = named, default = UnpackList::default())] identifiers: UnpackList<String>,
        #[starlark(require = named, default = UnpackList::default())] back_references: UnpackList<String>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "secretWords": secret_words.items,
            "identifiers": identifiers.items,
            "backReferences": back_references.items,
        });
        listed_stage(heap, STAGE_RESOURCES, given)
    }

    /// The containment stage: each resource inside its nearest listed ancestor, else its resource group.
    fn containment<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_CONTAINMENT, json!({})))
    }

    /// The references stage: the resources joined by the resource IDs in their payloads, except the back-reference
    /// properties, besides `back_references`.
    fn references<'v>(
        #[starlark(require = named, default = UnpackList::default())] back_references: UnpackList<String>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        listed_stage(heap, STAGE_REFERENCES, json!({"backReferences": back_references.items}))
    }

    /// The dependencies stage: the template's `dependsOn`.
    fn dependencies<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_DEPENDENCIES, json!({})))
    }
}
