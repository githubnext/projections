//! The `tetragon-policies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/tetragon`, over the policies the policies stage reads. With the `scripts` feature.
//!
//! The module exports `tetragon`: the stage names (`tetragon.POLICIES` is [`STAGE_POLICIES`], and so on), a factory
//! for each stage (`tetragon.workloads(paths = ["deploy/apps/*.yaml"])`) and `tetragon.defaults(options)`, the
//! built-in's pipeline. A script's stage goes after the policies stage and gets the shared graph context
//! ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the policies, their probes, selectors, hooks and subjects, and the relationships between
//! them; sets values of its own; removes a policy with every relationship to it, which the later stages then leave
//! out too; adds entities and relationships; and reports warnings. What the policies say stays as they say it.

use crate::pipeline::{
    Pipeline, STAGE_AGENT, STAGE_CRDS, STAGE_KERNELS, STAGE_POLICIES, STAGE_SOURCES, STAGE_WORKLOADS, Stage, agent_stage, crds,
    kernels_stage, policies, sources_stage, workloads_stage,
};
use crate::{Database, Helm, Kustomize, Options, Sources, extract, options, workload_kinds};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, runs_as_defined, to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/tetragon";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `tetragon-policies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "tetragon",
    version: SCRIPT_VERSION,
    members: tetragon_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `tetragon-policies`.
const RULES: GraphRules = GraphRules {
    noun: "entity",
    drawn_by: STAGE_POLICIES,
    drawn_from: "the policies",
    // Every name the built-in may write on what it draws (policies, selectors, probes, hooks, subjects, kernels,
    // workloads and the agent), including ones it writes only when the source has them, and the findings it reports:
    // a script never supplies one, even where the built-in drew none.
    drawn_values: &[
        "engine",
        "resource",
        "name",
        "namespace",
        "path",
        "mode",
        "modeSource",
        "scope",
        "nodes",
        "nodeSelector",
        "probes",
        "selectors",
        "enforcing",
        "effect",
        "options",
        "enforcers",
        "states",
        "templated",
        "unmodeled",
        "unmodelled",
        "invalid",
        "findings",
        "conditions",
        "binaries",
        "actions",
        "enforcement",
        "macros",
        "ordinal",
        "implicit",
        "label",
        "hookType",
        "target",
        "syscall",
        "return",
        "viaList",
        "raw",
        "binary",
        "stability",
        "category",
        "subjectKind",
        "match",
        "operator",
        "parent",
        "followChildren",
        "message",
        "tags",
        "args",
        "data",
        "returnArg",
        "returnArgAction",
        "ignore",
        "btfPath",
        "binaryDigests",
        "all",
        "host",
        "pods",
        "containers",
        "display",
        "kernel",
        "config",
        "symbols",
        "errorInjection",
        "labels",
        "policyFilter",
        "persistentEnforcement",
        "policyCrds",
    ],
    drawn_ids: &[
        "policy:",
        "probe:",
        "selector:",
        "hook:",
        "subject:",
        "binary:",
        "agent:",
        "kernel:",
        "workload:",
        // The relationships, which share the items' IDs: an entity a script adds before a later stage (the workloads',
        // say) draws one would take its ID.
        "applies-to:",
        "attaches:",
        "covers:",
        "declares:",
        "filters:",
    ],
    // A policy's probes, and a probe's selectors, go with it when a script removes it, as what they contain does.
    drawn_kinds: &[],
    owns: &["declares", "filters"],
};

/// The extraction `script` composes, of the policies the definition selects at the revision `cx` examines: as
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
    // A stage before the policies stage has no entities to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let draws = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_POLICIES);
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

/// The sources `sources` names, as the inputs of the same names.
fn sources_json(sources: &Sources) -> Json {
    match sources {
        Sources::Rendered(path) => json!({"renderedManifestsPath": path}),
        Sources::Selected {
            helm,
            kustomize,
            paths,
            exclude,
        } => json!({
            "helm": helm.as_ref().map(helm_json),
            "kustomize": kustomize.as_ref().map(kustomize_json),
            "paths": paths,
            "exclude": exclude,
        }),
    }
}

/// `inputs.helm` as `helm` gives it.
fn helm_json(helm: &Helm) -> Json {
    json!({
        "chart": helm.chart,
        "helmPath": helm.helm_path,
        "releaseName": helm.release_name,
        "namespace": helm.namespace,
        "values": helm.values,
    })
}

/// `inputs.kustomize` as `kustomize` gives it.
fn kustomize_json(kustomize: &Kustomize) -> Json {
    json!({"path": kustomize.path, "kustomizePath": kustomize.kustomize_path})
}

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    let mut given = sources_json(&options.sources);
    given["namespace"] = json!(options.namespace);
    given["crdPath"] = json!(options.crd_paths);
    given["agentValuesPath"] = json!(options.agent_values_path);
    given["kernelProfilesPath"] = json!(options.kernel_profiles_path);
    given["workloadPaths"] = json!(options.workload_paths);
    given
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context ([`run_script`]). `drawn` says whether the policies stage runs before it; `defined` are the definition's own
/// options.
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

/// Runs `script` over the model lent as lists: its entities, then its hooks and subjects, and its relationships. Then
/// takes back what the script leaves, each hook and subject to its own map, and leaves a policy the script removed out
/// of what the later stages read (its identity, workload scope and resource), so they draw nothing to it.
fn run_script(database: &mut Database, script: impl FnOnce(&mut Vec<Json>, &mut Vec<Json>) -> Result<()>) -> Result<()> {
    let model = &mut database.model;
    let before: BTreeSet<String> = model
        .entities
        .iter()
        .filter_map(|entity| entity["id"].as_str().map(str::to_owned))
        .collect();
    let hooks: BTreeSet<String> = model.hooks.keys().cloned().collect();
    let subjects: BTreeSet<String> = model.subjects.keys().cloned().collect();
    let mut entities = std::mem::take(&mut model.entities);
    entities.extend(std::mem::take(&mut model.hooks).into_values());
    entities.extend(std::mem::take(&mut model.subjects).into_values());
    let owned = owned(&model.relationships);
    let ran = script(&mut entities, &mut model.relationships);
    let mut kept = BTreeSet::new();
    for entity in entities {
        let id = entity["id"].as_str().unwrap_or_default().to_owned();
        kept.insert(id.clone());
        if hooks.contains(&id) {
            model.hooks.insert(id, entity);
        } else if subjects.contains(&id) {
            model.subjects.insert(id, entity);
        } else {
            model.entities.push(entity);
        }
    }
    let removed: BTreeSet<&String> = before.difference(&kept).collect();
    model.identities.retain(|policy, _| !removed.contains(policy));
    model.scopes.retain(|(policy, _)| !removed.contains(policy));
    model.resources.retain(|policy, _| !removed.contains(policy));
    // A removed policy's probes and selectors are its own, and a removed probe's selectors are its own, so they go with
    // it, now, while the edges that say so are there; the hooks and subjects they reach may be another policy's too, so
    // they stay.
    let orphaned: BTreeSet<&String> = removed.iter().filter_map(|removed| owned.get(*removed)).flatten().collect();
    model
        .entities
        .retain(|entity| !entity["id"].as_str().is_some_and(|id| orphaned.contains(&id.to_owned())));
    model.relationships.retain(|r| {
        let touches = |end: &str| r[end].as_str().is_some_and(|id| orphaned.contains(&id.to_owned()));
        !touches("from") && !touches("to")
    });
    ran
}

/// What goes with each policy and probe, by its ID: a policy's probes and their selectors, and a probe's selectors.
fn owned(relationships: &[Json]) -> BTreeMap<String, BTreeSet<String>> {
    let edges = |kind: &'static str| {
        relationships
            .iter()
            .filter(move |r| r["kind"] == kind)
            .filter_map(|r| Some((r["from"].as_str()?, r["to"].as_str()?)))
    };
    let mut selectors: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (probe, selector) in edges("filters") {
        selectors.entry(probe).or_default().push(selector);
    }
    let mut owned: BTreeMap<String, BTreeSet<String>> = selectors
        .iter()
        .map(|(probe, selectors)| {
            (
                (*probe).to_owned(),
                selectors.iter().map(|selector| (*selector).to_owned()).collect(),
            )
        })
        .collect();
    for (policy, probe) in edges("declares") {
        let entry = owned.entry(policy.to_owned()).or_default();
        entry.insert(probe.to_owned());
        entry.extend(selectors.get(probe).into_iter().flatten().map(|selector| (*selector).to_owned()));
    }
    owned
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options: the sources stage runs
/// `helm` or `kustomize` only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    let options = crate::options::stage_options(given)?;
    Ok(match name {
        STAGE_SOURCES => {
            let runs = matches!(&options.sources, Sources::Selected { helm, kustomize, .. } if helm.is_some() || kustomize.is_some());
            runs_as_defined(STAGE_SOURCES, "helm or kustomize", runs, options.sources == defined.sources)?;
            sources_stage(options.sources)
        }
        STAGE_CRDS => crds(options.crd_paths),
        STAGE_POLICIES => policies(options.namespace),
        STAGE_AGENT => agent_stage(options.agent_values_path),
        STAGE_KERNELS => kernels_stage(options.kernel_profiles_path),
        STAGE_WORKLOADS => workloads_stage(options.workload_paths, options.namespace, workload_kinds()),
        _ => bail!("tetragon-policies has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// `options`' fields `names`, as a stage's part of them.
fn part(options: &Json, names: &[&str]) -> Json {
    Json::Object(names.iter().map(|name| ((*name).to_owned(), options[*name].clone())).collect())
}

/// A dict a factory is given, as JSON, or `None`.
fn dict(value: NoneOr<Value>, name: &str) -> anyhow::Result<Json> {
    value.into_option().map_or(Ok(Json::Null), |value| to_json(value, name))
}

/// The members of `tetragon`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn tetragon_module(builder: &mut GlobalsBuilder) {
    const SOURCES: &str = STAGE_SOURCES;
    const CRDS: &str = STAGE_CRDS;
    const POLICIES: &str = STAGE_POLICIES;
    const AGENT: &str = STAGE_AGENT;
    const KERNELS: &str = STAGE_KERNELS;
    const WORKLOADS: &str = STAGE_WORKLOADS;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(
                heap,
                STAGE_SOURCES,
                part(&options, &["renderedManifestsPath", "helm", "kustomize", "paths", "exclude"]),
            )?,
            checked(heap, STAGE_CRDS, part(&options, &["crdPath"]))?,
            checked(heap, STAGE_POLICIES, part(&options, &["namespace"]))?,
            checked(heap, STAGE_AGENT, part(&options, &["agentValuesPath"]))?,
            checked(heap, STAGE_KERNELS, part(&options, &["kernelProfilesPath"]))?,
            checked(heap, STAGE_WORKLOADS, part(&options, &["workloadPaths", "namespace"]))?,
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The sources stage: the one already rendered file `rendered`, else what the chart `helm` and the kustomization
    /// `kustomize` (dicts as `inputs.helm` and `inputs.kustomize`) render and the files `paths` selects but `exclude`
    /// leaves out.
    fn sources<'v>(
        #[starlark(require = named, default = NoneOr::None)] rendered: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] helm: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] kustomize: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] exclude: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "renderedManifestsPath": rendered.into_option(),
            "helm": dict(helm, "helm")?,
            "kustomize": dict(kustomize, "kustomize")?,
            "paths": paths.into_option().map(|list| list.items),
            "exclude": exclude.into_option().map(|list| list.items),
        });
        checked(heap, STAGE_SOURCES, given)
    }

    /// The CRDs stage: the policy CRDs in the files `paths` names, which policies are checked against.
    fn crds<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_CRDS, json!({"crdPath": paths.into_option().map(|list| list.items)}))
    }

    /// The policies stage: every policy in the sources, a namespaced one without a namespace in `namespace`.
    fn policies<'v>(
        #[starlark(require = named, default = NoneOr::None)] namespace: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_POLICIES, json!({"namespace": namespace.into_option()}))
    }

    /// The agent stage: the Tetragon agent from the Helm values `path` names, and the policies its settings stop.
    fn agent<'v>(#[starlark(require = named, default = NoneOr::None)] path: NoneOr<&str>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_AGENT, json!({"agentValuesPath": path.into_option()}))
    }

    /// The kernels stage: the kernel profiles `path` describes, and what they can't load.
    fn kernels<'v>(#[starlark(require = named, default = NoneOr::None)] path: NoneOr<&str>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_KERNELS, json!({"kernelProfilesPath": path.into_option()}))
    }

    /// The workloads stage: the workloads in the files `paths` selects, a namespaced one without a namespace in
    /// `namespace`, and which policies cover them.
    fn workloads<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] namespace: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({"workloadPaths": paths.into_option().map(|list| list.items), "namespace": namespace.into_option()});
        checked(heap, STAGE_WORKLOADS, given)
    }
}
