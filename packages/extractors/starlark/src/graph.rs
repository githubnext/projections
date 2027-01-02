//! The context a built-in's script stages get when the built-in draws its items as plain lists of entities and
//! relationships ([`GraphHost`]): read them as dicts and lists (copies), set an entity's values, remove one with what it
//! contains, add entities and relationships, and report warnings. A binding gives its own [`GraphRules`]: what an item
//! is called, the stage that draws them, and the values that stage writes, which a script doesn't set. A stage that
//! runs before the drawing stage has nothing to read, so every method fails there.

use crate::constants::DERIVED;
use crate::convert::{item_to_starlark, to_data, to_json};
use crate::script::Runtime;
use allocative::Allocative;
use anyhow::{anyhow, bail};
use projections_extractor_sdk::{Diagnostic, relationship};
use serde_json::{Value as Json, json};
use starlark::any::ProvidesStaticType;
use starlark::environment::{Methods, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::dict::DictRef;
use starlark::values::list::{AllocList, UnpackList};
use starlark::values::none::{NoneOr, NoneType};
use starlark::values::{NoSerialize, OwnedFrozenValue, StarlarkPagablePanic, StarlarkValue, Value, starlark_value};
use starlark::{starlark_module, starlark_simple_value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display};
use std::rc::Rc;

mod lookup;

pub use lookup::Lookup;

/// What a binding's graph context says and keeps: the words its failures use, and the values its drawing stage owns.
pub struct GraphRules {
    /// What an item is called in a failure: `module or declaration`, `package`.
    pub noun: &'static str,
    /// The stage that draws the items (`terraform-modules/graph`), which a script's stage runs after.
    pub drawn_by: &'static str,
    /// What that stage draws the items from: `the files`, `the lockfile`.
    pub drawn_from: &'static str,
    /// The names in an entity's `data` that stage writes from what it reads, which a script doesn't set.
    pub drawn_values: &'static [&'static str],
    /// The IDs that stage gives what it draws, in any revision: a prefix ending in `:` names a namespace
    /// (`package:`), [`UNNAMESPACED`](crate::UNNAMESPACED) every ID without one (a Terraform address), anything else one ID (`project-root`).
    /// What a script adds takes none of them as its ID or a previous ID, so a comparison never matches it to an entity
    /// the built-in drew in another revision.
    pub drawn_ids: &'static [&'static str],
    /// The kinds of relationship only that stage draws, whose IDs don't name their entities by their IDs: a script
    /// relates nothing by them.
    pub drawn_kinds: &'static [&'static str],
    /// The kinds of relationship besides `contains` whose target is its source's own, and so goes with it when a script
    /// removes it, at once (a policy's `declares` its probes).
    pub owns: &'static [&'static str],
}

/// The values the built-in's stages wrote on each entity (the names in its `data`), recorded as each script stage
/// after the drawing stage starts, so no script stage changes them: they're what the built-in read. What a stage of
/// the built-in's own writes later (a finding, say) is recorded by the next script stage; what a script sets, and the
/// entities it adds, stay its own. A binding shares one across its run's stages, and gives each stage's [`GraphHost`]
/// a reference to it.
#[derive(Clone, Default)]
pub struct DrawnValues(Rc<RefCell<Recorded>>);

/// What [`DrawnValues`] keeps.
#[derive(Default)]
struct Recorded {
    /// The kind of each entity the built-in drew, by its ID.
    kinds: BTreeMap<String, String>,
    /// The names the built-in wrote on any entity of a kind, by the kind.
    by_kind: BTreeMap<String, BTreeSet<String>>,
    /// The values scripts set, as (entity ID, name).
    set: BTreeSet<(String, String)>,
    /// The entities scripts added, by ID.
    added: BTreeSet<String>,
}

impl DrawnValues {
    /// Records the names in each of `entities`' `data` that the built-in wrote: every name, besides those scripts set
    /// and on the entities they added.
    pub fn record(&self, entities: &[Json]) {
        let mut recorded = self.0.borrow_mut();
        let Recorded {
            kinds,
            by_kind,
            set,
            added,
        } = &mut *recorded;
        for entity in entities {
            let Some(id) = entity["id"].as_str().filter(|id| !added.contains(*id)) else {
                continue;
            };
            let names = entity["data"].as_object().into_iter().flat_map(|data| data.keys());
            let own = |name: &&String| !set.contains(&(id.to_owned(), (*name).clone()));
            let names: Vec<String> = names.filter(own).cloned().collect();
            let kind = entity["kind"].as_str().unwrap_or_default().to_owned();
            by_kind.entry(kind.clone()).or_default().extend(names);
            kinds.insert(id.to_owned(), kind);
        }
    }

    /// Whether the built-in drew the entity `id`, even if a script has since removed it.
    fn drew(&self, id: &str) -> bool {
        self.0.borrow().kinds.contains_key(id)
    }

    /// Whether the value `name` of the entity `id` is the built-in's: it wrote it on an entity of that kind it drew, this
    /// one or another. A name a script set there stays the script's.
    fn holds(&self, id: &str, name: &str) -> bool {
        let recorded = self.0.borrow();
        if recorded.set.contains(&(id.to_owned(), name.to_owned())) || recorded.added.contains(id) {
            return false;
        }
        recorded
            .kinds
            .get(id)
            .and_then(|kind| recorded.by_kind.get(kind))
            .is_some_and(|names| names.contains(name))
    }

    /// That a script set the value `name` on the entity `id`.
    fn set_by_script(&self, id: &str, name: &str) {
        self.0.borrow_mut().set.insert((id.to_owned(), name.to_owned()));
    }

    /// That a script added the entity `id`.
    fn added_by_script(&self, id: &str) {
        self.0.borrow_mut().added.insert(id.to_owned());
    }

    /// That a script removed the entities `ids`: what it set and added on them is forgotten, so an entity a later stage
    /// of the built-in draws under one of those IDs is the built-in's.
    fn removed_by_script(&self, ids: &BTreeSet<String>) {
        let mut recorded = self.0.borrow_mut();
        recorded.added.retain(|id| !ids.contains(id));
        recorded.set.retain(|(id, _)| !ids.contains(id));
    }
}

/// What a script's stage reads and changes through a graph context: the entities and relationships drawn, whether
/// they're drawn yet, the binding's rules, and the run it's part of. The evaluator holds it while the stage runs; run
/// a stage with it as `host.run(run)`.
#[derive(ProvidesStaticType)]
pub struct GraphHost<'a> {
    pub entities: &'a mut Vec<Json>,
    pub relationships: &'a mut Vec<Json>,
    pub runtime: &'a Runtime,
    /// The script's stage, which its warnings are reported under.
    pub stage: &'a str,
    /// Whether the drawing stage ([`GraphRules::drawn_by`]) ran before this one.
    pub drawn: bool,
    pub rules: &'a GraphRules,
    /// The values the drawing stage wrote, which `value` doesn't change besides [`GraphRules::drawn_values`]; `None`
    /// to keep only those.
    pub recorded: Option<&'a DrawnValues>,
    /// How the methods find what they name: `&Lookup::default()`.
    pub lookup: &'a Lookup,
}

impl GraphHost<'_> {
    /// Runs the script's stage, its function `run`, over this graph, which is without what it removed once it ends.
    pub fn run(self, run: &OwnedFrozenValue) -> anyhow::Result<()> {
        let GraphHost {
            entities,
            relationships,
            runtime,
            stage,
            drawn,
            rules,
            recorded,
            lookup,
        } = self;
        // The stage borrows a host of its own for as long as it lives, so the graph is compacted after it.
        let ran = {
            let mut host = GraphHost {
                entities: &mut *entities,
                relationships: &mut *relationships,
                runtime,
                stage,
                drawn,
                rules,
                recorded,
                lookup,
            };
            runtime.run_stage(stage, run, GraphContext, &mut host)
        };
        compact(&mut GraphHost {
            entities,
            relationships,
            runtime,
            stage,
            drawn,
            rules,
            recorded,
            lookup,
        });
        ran
    }
}

/// `host`'s graph without what its stage has removed so far.
fn compact(host: &mut GraphHost) {
    if let Some(removed) = host.lookup.compact(host.entities, host.relationships)
        && let Some(recorded) = host.recorded
    {
        recorded.removed_by_script(&removed);
    }
}

/// Whether a relationship of `kind` makes its target go with its source: `contains`, or one of
/// [`GraphRules::owns`].
fn owning(rules: &GraphRules) -> impl Fn(&str) -> bool + '_ {
    |kind| kind == "contains" || rules.owns.contains(&kind)
}

/// The context a script's stage function receives over a [`GraphHost`].
#[derive(Debug, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub struct GraphContext;

starlark_simple_value!(GraphContext);

impl Display for GraphContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "graph.context")
    }
}

#[starlark_value(type = "graph.context")]
impl<'v> StarlarkValue<'v> for GraphContext {
    fn get_methods() -> Option<&'static Methods> {
        starlark::methods_static!(METHODS = context_methods);
        Some(METHODS.methods())
    }
}

/// The run's host, which the evaluator holds while a stage runs, once the drawing stage has drawn the items.
fn host<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>) -> anyhow::Result<&'a mut GraphHost<'e>> {
    let host = eval
        .extra_mut
        .as_deref_mut()
        .and_then(|extra| extra.downcast_mut::<GraphHost<'e>>())
        .ok_or_else(|| anyhow!("The context is only usable while its stage runs"))?;
    if !host.drawn {
        bail!("The entities are drawn by {}: put this stage after it", host.rules.drawn_by);
    }
    Ok(host)
}

/// Where the entity `id` is, or a failure saying no entity is named so.
fn known(host: &mut GraphHost, id: &str) -> anyhow::Result<usize> {
    let noun = host.rules.noun;
    host.lookup
        .entity(host.entities, id)
        .ok_or_else(|| anyhow!("No {noun} is named {id:?}"))
}

/// Whether `id` is the drawing stage's: in one of its [`GraphRules::drawn_ids`], in any revision, or one it drew in this
/// one, even if a script stage has removed it since.
fn claimed(host: &GraphHost, id: &str) -> bool {
    crate::ids::reserved(host.rules.drawn_ids, id) || host.recorded.is_some_and(|recorded| recorded.drew(id))
}

/// Whether an item, an entity or a relationship, already has the ID `id`: they share one namespace.
fn taken(host: &mut GraphHost, id: &str) -> bool {
    host.lookup.entity(host.entities, id).is_some() || host.lookup.relationship(host.relationships, id)
}

#[starlark_module]
fn context_methods(builder: &mut MethodsBuilder) {
    /// The entities drawn, in order, as dicts (copies). With `kind`, only those of that kind; with `type`, only those
    /// whose `data["type"]` is that.
    fn entities<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = named, default = NoneOr::None)] kind: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] r#type: NoneOr<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        compact(host);
        let (kind, wanted) = (kind.into_option(), r#type.into_option());
        let entities: Vec<Value<'v>> = host
            .entities
            .iter()
            .filter(|entity| kind.is_none_or(|kind| entity["kind"] == kind))
            .filter(|entity| wanted.is_none_or(|wanted| entity["data"]["type"] == wanted))
            .map(|entity| item_to_starlark(heap, entity))
            .collect();
        Ok(heap.alloc(AllocList(entities)))
    }

    /// The entity `id`, as a dict (a copy), or `None`.
    fn entity<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let found = host.lookup.entity(host.entities, id).map(|at| &host.entities[at]);
        Ok(item_to_starlark(heap, found.unwrap_or(&Json::Null)))
    }

    /// The relationships drawn, in order, as dicts (copies). With `kind`, only those of that kind.
    fn relationships<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = named, default = NoneOr::None)] kind: NoneOr<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        compact(host);
        let kind = kind.into_option();
        let relationships: Vec<Value<'v>> = host
            .relationships
            .iter()
            .filter(|relationship| kind.is_none_or(|kind| relationship["kind"] == kind))
            .map(|relationship| item_to_starlark(heap, relationship))
            .collect();
        Ok(heap.alloc(AllocList(relationships)))
    }

    /// Removes the entity `id`, what it contains or owns (through `contains` relationships and those of a kind
    /// [`GraphRules::owns`] names, at any depth), and every
    /// relationship to or from them.
    fn remove<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = host(eval)?;
        known(host, id)?;
        host.lookup.remove(host.relationships, id, owning(host.rules));
        Ok(NoneType)
    }

    /// Sets the value `name` of the entity `id` (its `data[name]`): a string, number, bool or `None`. The values the
    /// drawing stage writes from what it reads aren't a script's to set.
    fn value<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        #[starlark(require = pos)] name: &str,
        #[starlark(require = pos)] value: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let value = to_data(value, "a value")?;
        let host = host(eval)?;
        let rules = host.rules;
        if value.is_array() || value.is_object() {
            bail!("A {}'s value is a string, number, bool or None, not a list or dict", rules.noun);
        } else if name.is_empty() {
            bail!("A value's name is a nonempty string, such as \"owner\"");
        }
        let at = known(host, id)?;
        // A name the drawing stage draws is reserved on what it drew, even where it drew none; a script's own entity is
        // the script's to describe.
        let drawn = host.recorded.is_none_or(|recorded| recorded.drew(id));
        if drawn && rules.drawn_values.contains(&name) {
            bail!(
                "{name:?} is a value {} draws from {}: name the script's own, such as \"owner\"",
                rules.drawn_by,
                rules.drawn_from
            );
        }
        if host.recorded.is_some_and(|recorded| recorded.holds(id, name)) {
            bail!("{id}'s {name:?} is a value the built-in drew from what it read: name the script's own, such as \"owner\"");
        }
        let entity = &mut host.entities[at];
        if !entity["data"].is_object() {
            entity["data"] = json!({});
        }
        entity["data"][name] = value;
        if let Some(recorded) = host.recorded {
            recorded.set_by_script(id, name);
        }
        Ok(NoneType)
    }

    /// Adds `entity`, a dict with at least an `id`, `kind` and `label`. Its evidence is that of the entities
    /// `evidence_from` names, then the script's line that added it; its confidence `derived` unless it says otherwise.
    fn add<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] entity: Value<'v>,
        #[starlark(require = named, default = UnpackList::default())] evidence_from: UnpackList<String>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        // Its `data` is free-form data, which the writer writes with its numbers exact; the rest is literal.
        let Some(dict) = DictRef::from_value(entity) else {
            bail!("add takes a dict: {{\"id\": ..., \"kind\": ..., \"label\": ...}}");
        };
        let mut fields = serde_json::Map::new();
        for (key, value) in dict.iter() {
            let Some(key) = key.unpack_str() else {
                bail!("add's entity's keys are strings, not {}", key.to_repr());
            };
            let field = if key == "data" {
                if DictRef::from_value(value).is_none() {
                    bail!("add's entity's data is a dict, not {} ({})", value.to_repr(), value.get_type());
                }
                to_data(value, "add's entity's data")?
            } else {
                to_json(value, &format!("add's entity's {key}"))?
            };
            fields.insert(key.to_owned(), field);
        }
        drop(dict);
        let evidence = script_evidence(eval)?;
        let host = host(eval)?;
        compact(host);
        for field in ["id", "kind", "label"] {
            if !fields
                .get(field)
                .is_some_and(|value| value.as_str().is_some_and(|text| !text.is_empty()))
            {
                bail!("add's entity needs a nonempty string {field:?}");
            }
        }
        let id = fields["id"].as_str().unwrap_or_default().to_owned();
        if taken(host, &id) {
            bail!("Another item is already named {id:?}: give what the script adds a prefix of its own, such as \"team:\"");
        } else if let Some(previous) = fields
            .get("previousIds")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            // An item the extraction has now, a relationship say, is no previous ID either: the Engine rejects one.
            .find(|previous| claimed(host, previous) || taken(host, previous))
            .map(str::to_owned)
        {
            bail!(
                "{previous:?} is an ID {} gives what it draws, or an item's now, so it's no previous ID of what the script adds: a replacement is a removal and an addition",
                host.rules.drawn_by
            );
        } else if claimed(host, &id) {
            bail!(
                "{id:?} is an ID {} gives what it draws, in this revision or another: give what the script adds a prefix of its own, such as \"team:\"",
                host.rules.drawn_by
            );
        }
        let mut all = match fields.remove("evidence") {
            Some(Json::Array(items)) => items,
            None => vec![],
            Some(_) => bail!("add's entity's evidence is a list"),
        };
        for from in &evidence_from.items {
            let noun = host.rules.noun;
            let source = known(host, from).map_err(|_| anyhow!("evidence_from names {from:?}, which no {noun} is"))?;
            all.extend(host.entities[source]["evidence"].as_array().cloned().unwrap_or_default());
        }
        all.push(evidence);
        fields.insert("evidence".into(), Json::Array(all));
        fields.entry("confidence").or_insert_with(|| json!(DERIVED));
        if let Some(recorded) = host.recorded {
            recorded.added_by_script(&id);
        }
        host.entities.push(Json::Object(fields));
        host.lookup.added(&id, host.entities.len() - 1);
        Ok(NoneType)
    }

    /// Relates `source` to `target` with a relationship of `kind`, such as `contains`.
    fn relate<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] kind: &str,
        #[starlark(require = pos)] source: &str,
        #[starlark(require = pos)] target: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let evidence = script_evidence(eval)?;
        let host = host(eval)?;
        if kind.is_empty() {
            bail!("A relationship's kind is a nonempty string, such as \"contains\"");
        }
        if host.rules.drawn_kinds.contains(&kind) {
            bail!(
                "{} draws every {kind:?} relationship: relate {source:?} to {target:?} by another kind",
                host.rules.drawn_from
            );
        }
        known(host, source)?;
        known(host, target)?;
        let mut related = relationship(kind, source, target);
        let id = related["id"].as_str().unwrap_or_default().to_owned();
        if taken(host, &id) {
            bail!("{source:?} is already related to {target:?} by {kind:?}, or an item is named {id:?}");
        }
        related["confidence"] = json!(DERIVED);
        related["evidence"] = json!([evidence]);
        host.lookup.related(&related, owning(host.rules));
        host.relationships.push(related);
        Ok(NoneType)
    }

    /// Reports `message` as one of the extraction's warnings, at the entity `at` names (where its evidence says it's
    /// declared), or else, and when that entity's evidence names no source, at the script's line.
    fn warn<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] message: &str,
        #[starlark(require = named, default = NoneOr::None)] at: NoneOr<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let evidence = script_evidence(eval)?;
        let host = host(eval)?;
        let declared = match at.into_option() {
            Some(id) => {
                let at = known(host, id)?;
                Some(host.entities[at]["evidence"][0].clone())
            }
            None => None,
        };
        let located = declared.filter(|declared| declared["source"].is_string()).unwrap_or(evidence);
        let mut warning = Diagnostic::new(message);
        if let Some(source) = located["source"].as_str() {
            warning = warning.at(source, located["location"]["line"].as_u64());
        }
        warning.code = Some(host.stage.to_owned());
        host.runtime.warn(warning);
        Ok(NoneType)
    }
}

/// The evidence of the script's line a context method was called from.
fn script_evidence(eval: &mut Evaluator<'_, '_, '_>) -> anyhow::Result<Json> {
    let runtime = host(eval)?.runtime;
    Ok(runtime.evidence(eval))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_drawn_on_one_entity_of_a_kind_is_the_built_in_s_on_all_of_that_kind() {
        let recorded = DrawnValues::default();
        recorded.record(&[
            json!({"id": "a", "kind": "package", "data": {"version": "1.0.0", "transitive": true}}),
            json!({"id": "b", "kind": "package", "data": {"version": "2.0.0"}}),
            json!({"id": "p", "kind": "project", "data": {}}),
        ]);
        assert!(recorded.holds("b", "transitive"));
        assert!(!recorded.holds("p", "transitive"));
        assert!(!recorded.holds("b", "owner"));
        assert!(recorded.drew("a") && !recorded.drew("team:x"));
        // What a script sets is its own, even a name the built-in writes elsewhere.
        recorded.set_by_script("p", "owner");
        assert!(!recorded.holds("p", "owner"));
    }
}
