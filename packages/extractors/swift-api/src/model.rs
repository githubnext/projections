//! Symbol graphs to `api/v0`: each public symbol of the selected modules,
//! with its declaration and contract, under its module or the type it is a
//! member of. Members a module adds to another module's types are grouped
//! under an extension of that type.

mod contract;
mod fragments;

use anyhow::Result;
use contract::Facts;
use projections_extractor_sdk::{Diagnostic, extraction, fail, relationship};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Conformances every type has implicitly, which say nothing about its API.
const IMPLICIT: [&str; 3] = ["Swift.Copyable", "Swift.Escapable", "Swift.SendableMetatype"];

/// One symbol and the module whose graph declares it.
struct Symbol<'a> {
    module: &'a str,
    value: &'a Value,
}

impl Symbol<'_> {
    fn path(&self) -> String {
        self.value["pathComponents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(".")
    }

    fn kind(&self) -> &str {
        self.value["kind"]["identifier"].as_str().unwrap_or_default()
    }

    /// Its ID: `swift:Ledger.Entry.init(amount:kind:)`; for an extension of
    /// a type the graph doesn't have, from another module, and the extension's
    /// members, `swift:Ledger/extension LedgerCore.Amount.description`.
    /// `in_graph` says whether the type it is a member of is in the graph,
    /// as a type a module re-exports (`@_exported import`) is.
    fn id(&self, in_graph: bool) -> String {
        let extended = self.value["swiftExtension"]["extendedModule"]
            .as_str()
            .filter(|extended| *extended != self.module);
        match extended {
            Some(extended) if !in_graph => format!("swift:{}/extension {extended}.{}", self.module, self.path()),
            _ => format!("swift:{}.{}", self.module, self.path()),
        }
    }
}

/// Where a source file is, for evidence: the package's absolute directory as
/// the compiler saw it, and the same directory relative to the repository.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub absolute: Option<String>,
    pub base: String,
}

/// A symbol's key: the module whose graph declares it, and its precise
/// identifier. Two modules' graphs can both hold a symbol (one module
/// re-exports another), each with that module's own relationships.
type Key<'a> = (&'a str, &'a str);

/// The `api/v0` extraction of `modules`' public symbols in `graphs`: a declaration for each, contained by its module or
/// the type it is a member of, with its contract facts.
pub fn api(graphs: &[Value], modules: &BTreeSet<String>, sources: &Sources) -> Result<Value> {
    let mut symbols: BTreeMap<Key, Symbol> = BTreeMap::new();
    let mut relationships: Vec<(&str, &Value)> = Vec::new();
    for graph in graphs {
        let module = graph["module"]["name"].as_str().unwrap_or_default();
        if !modules.contains(module) {
            continue;
        }
        if graph["metadata"]["formatVersion"]["major"] != 0 {
            return Err(fail(
                "The symbol graphs are in a format this extractor doesn't read: generate them with a Swift compiler that writes format 0.x",
                Some(Diagnostic::new(format!(
                    "Unsupported symbol graph format {}; expected 0.x",
                    graph["metadata"]["formatVersion"]
                ))),
            ));
        }
        for value in graph["symbols"].as_array().into_iter().flatten() {
            if let Some(usr) = value["identifier"]["precise"].as_str() {
                symbols.insert((module, usr), Symbol { module, value });
            }
        }
        relationships.extend(
            graph["relationships"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|relationship| (module, relationship)),
        );
    }
    let mut builder = Builder {
        entities: BTreeMap::new(),
        declarations: BTreeMap::new(),
        relationships: Vec::new(),
        sources,
    };
    for module in modules {
        builder.entity(
            format!("swift:{module}"),
            "module",
            module,
            format!("module {module}"),
            json!({"declaration": "module", "term": "module", "visibility": "public"}),
            None,
        );
    }
    let facts = facts(&symbols, &relationships);
    let id_of = |key: &Key| -> Option<String> {
        let symbol = symbols.get(key)?;
        let parent = facts.parents.get(key).and_then(|parent| symbols.get(parent));
        Some(symbol.id(parent.is_some_and(|parent| parent.kind() != "swift.extension")))
    };
    for (key, symbol) in &symbols {
        if facts.defaults.contains(key) {
            continue;
        }
        let id = id_of(key).unwrap_or_default();
        let parent = facts
            .parents
            .get(key)
            .and_then(id_of)
            .unwrap_or_else(|| format!("swift:{}", symbol.module));
        builder.relationships.push(relationship("contains", &parent, &id));
        let mut own = facts.of(key);
        let parent = facts.parents.get(key).and_then(|parent| symbols.get(parent));
        own.inherited = parent.map(|parent| generic_names(parent.value)).unwrap_or_default();
        own.owner = parent.map(|parent| parent.path());
        builder.symbol(id, symbol, &own);
    }
    let (entities, mut relationships) = builder.finish();
    relationships.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    relationships.dedup_by(|a, b| a["id"] == b["id"]);
    Ok(extraction("api/v0", entities, relationships, Some(json!({"ecosystem": "swift"}))))
}

fn generic_names(value: &Value) -> Vec<String> {
    value["swiftGenerics"]["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["name"].as_str().map(str::to_owned))
        .collect()
}

/// What each module's relationships say about its symbols.
struct Known<'a> {
    parents: BTreeMap<Key<'a>, Key<'a>>,
    requirements: BTreeMap<Key<'a>, bool>,
    defaulted: BTreeSet<Key<'a>>,
    /// Default implementations, which aren't separate API.
    defaults: BTreeSet<Key<'a>>,
    supertypes: BTreeMap<Key<'a>, Vec<Value>>,
}

impl Known<'_> {
    fn of(&self, key: &Key) -> Facts {
        Facts {
            requirement: self.requirements.get(key).copied(),
            defaulted: self.defaulted.contains(key),
            supertypes: self.supertypes.get(key).cloned().unwrap_or_default(),
            ..Facts::default()
        }
    }
}

fn facts<'a>(symbols: &BTreeMap<Key<'a>, Symbol<'a>>, relationships: &[(&'a str, &'a Value)]) -> Known<'a> {
    let mut known = Known {
        parents: BTreeMap::new(),
        requirements: BTreeMap::new(),
        defaulted: BTreeSet::new(),
        defaults: BTreeSet::new(),
        supertypes: BTreeMap::new(),
    };
    for (module, relationship) in relationships {
        let (Some(source), Some(target)) = (relationship["source"].as_str(), relationship["target"].as_str()) else {
            continue;
        };
        let (source, target) = ((*module, source), (*module, target));
        match relationship["kind"].as_str().unwrap_or_default() {
            "memberOf" => {
                known.parents.insert(source, target);
            }
            kind @ ("requirementOf" | "optionalRequirementOf") => {
                known.parents.insert(source, target);
                known.requirements.insert(source, kind == "optionalRequirementOf");
            }
            "defaultImplementationOf" => {
                known.defaulted.insert(target);
                known.defaults.insert(source);
            }
            kind @ ("conformsTo" | "inheritsFrom") => {
                let name = symbols.get(&target).map(|symbol| format!("{}.{}", symbol.module, symbol.path()));
                let Some(name) = name.or_else(|| relationship["targetFallback"].as_str().map(str::to_owned)) else {
                    continue;
                };
                if IMPLICIT.contains(&name.as_str()) {
                    continue;
                }
                let protocol = symbols.get(&source).is_some_and(|symbol| symbol.kind() == "swift.protocol");
                let relation = if kind == "inheritsFrom" || protocol {
                    "extends"
                } else {
                    "implements"
                };
                known
                    .supertypes
                    .entry(source)
                    .or_default()
                    .push(json!({"relation": relation, "type": name}));
            }
            _ => {}
        }
    }
    for supertypes in known.supertypes.values_mut() {
        supertypes.sort_by_key(|supertype| supertype["type"].as_str().map(str::to_owned));
        supertypes.dedup();
    }
    known
}

struct Builder<'a> {
    entities: BTreeMap<String, Value>,
    /// Every declaration of each symbol entity.
    declarations: BTreeMap<String, Vec<Declaration>>,
    relationships: Vec<Value>,
    sources: &'a Sources,
}

/// One declaration of a symbol entity: its fragments, its own contract, the
/// constraints of the extension that declares it and where it is.
struct Declaration {
    fragments: Value,
    contract: Value,
    constraints: Vec<String>,
    evidence: Vec<Value>,
    /// Its file, line and column, to put declarations in source order.
    at: Option<(String, u64, u64)>,
}

impl Builder<'_> {
    fn entity(&mut self, id: String, kind: &str, label: &str, signature: String, contract: Value, evidence: Option<Value>) {
        let mut entity = json!({"id": id, "kind": kind, "label": label, "data": {"signature": signature, "contract": contract}, "confidence": "authoritative"});
        if let Some(evidence) = evidence {
            entity["evidence"] = evidence;
        }
        self.entities.insert(id, entity);
    }

    /// A symbol's entity. Declarations that share a path, such as overloads or
    /// a property declared in several constrained extensions, are one entity
    /// (see `merge`); an extension block's conformances go to the extension
    /// already there.
    fn symbol(&mut self, id: String, symbol: &Symbol, facts: &Facts) {
        if symbol.kind() == "swift.extension" {
            return self.extension(id, symbol, facts);
        }
        let Some(contract) = contract::contract(symbol.value, facts) else {
            return;
        };
        let text = fragments::text(&symbol.value["declarationFragments"]);
        let evidence = self.evidence(symbol.value);
        if !self.entities.contains_key(&id) {
            let (_, kind) = contract::declaration(symbol.kind()).unwrap_or(("function", "function"));
            let label = symbol.value["names"]["title"].as_str().unwrap_or_default().to_owned();
            self.entity(id.clone(), kind, &label, text, contract.clone(), evidence.clone());
        }
        self.declarations.entry(id).or_default().push(Declaration {
            fragments: symbol.value["declarationFragments"].clone(),
            contract,
            constraints: contract::extension_constraints(symbol.value),
            evidence: evidence.and_then(|evidence| evidence.as_array().cloned()).unwrap_or_default(),
            at: location(symbol.value),
        });
    }

    /// The entities, each built from all its declarations.
    fn finish(mut self) -> (Vec<Value>, Vec<Value>) {
        for (id, declarations) in &mut self.declarations {
            declarations.sort_by_key(|declaration| (declaration.at.is_none(), declaration.at.clone()));
            if let (Some(entity), [_, _, ..]) = (self.entities.get_mut(id), declarations.as_slice()) {
                merge(entity, declarations);
            }
        }
        (self.entities.into_values().collect(), self.relationships)
    }

    fn extension(&mut self, id: String, symbol: &Symbol, facts: &Facts) {
        let extended = format!(
            "{}.{}",
            symbol.value["swiftExtension"]["extendedModule"].as_str().unwrap_or_default(),
            symbol.path()
        );
        let existing = self.entities.entry(id.clone()).or_insert_with(|| {
            json!({"id": id, "kind": "extension", "label": format!("extension {extended}"), "confidence": "authoritative", "data": {
                "signature": format!("extension {extended}"),
                "contract": {"declaration": "implementation", "term": "extension", "visibility": "public", "type": {"text": extended}}
            }})
        });
        let contract = &mut existing["data"]["contract"];
        let mut supertypes: Vec<Value> = contract["supertypes"].as_array().cloned().unwrap_or_default();
        supertypes.extend(facts.supertypes.iter().cloned());
        supertypes.sort_by_key(|supertype| supertype["type"].as_str().map(str::to_owned));
        supertypes.dedup();
        if !supertypes.is_empty() {
            contract["supertypes"] = json!(supertypes);
            let conformances: Vec<&str> = supertypes.iter().filter_map(|supertype| supertype["type"].as_str()).collect();
            existing["data"]["signature"] = json!(format!("extension {extended}: {}", conformances.join(", ")));
        }
    }

    fn evidence(&self, symbol: &Value) -> Option<Value> {
        let uri = symbol["location"]["uri"].as_str()?;
        let absolute = self.sources.absolute.as_deref()?;
        let relative = crate::locations::uri_path(uri)?.strip_prefix(absolute)?.strip_prefix('/')?;
        let source = if self.sources.base.is_empty() || self.sources.base == "." {
            relative.to_owned()
        } else {
            format!("{}/{relative}", self.sources.base)
        };
        let line = symbol["location"]["position"]["line"].as_u64()? + 1;
        Some(json!([{"kind": "source", "source": source, "location": {"line": line}}]))
    }
}

/// An entity of several declarations. Its signature has a line for each, with
/// the constraints of its extension that not every declaration shares in its
/// `where` clause, so each line says which extension it is in. Its contract holds the
/// facts every declaration shares (the first one's kind), each declaration's
/// `signatures`, and each declaration's own contract in `native.declarations`.
fn merge(entity: &mut Value, declarations: &[Declaration]) {
    let shared: Vec<&String> = declarations[0]
        .constraints
        .iter()
        .filter(|constraint| declarations.iter().all(|other| other.constraints.contains(constraint)))
        .collect();
    let lines: Vec<String> = declarations
        .iter()
        .map(|declaration| {
            // As the compiler prints constraints in declarations: `S : Sequence`.
            let own: Vec<String> = declaration
                .constraints
                .iter()
                .filter(|constraint| !shared.contains(constraint))
                .map(|constraint| match constraint.split_once(": ") {
                    Some((lhs, rhs)) if !constraint.contains(" == ") => format!("{lhs} : {rhs}"),
                    _ => constraint.clone(),
                })
                .collect();
            fragments::constrained(&declaration.fragments, &own.iter().map(String::as_str).collect::<Vec<_>>())
        })
        .collect();
    let contracts: Vec<&Value> = declarations.iter().map(|declaration| &declaration.contract).collect();
    let mut contract = common(&contracts, &["declaration", "term", "visibility"]);
    if contracts[0].get("signatures").is_some() {
        let signatures: Vec<Value> = contracts
            .iter()
            .filter_map(|contract| contract["signatures"].as_array())
            .flatten()
            .cloned()
            .collect();
        contract.insert("signatures".into(), json!(signatures));
    }
    let natives: Vec<&Value> = contracts
        .iter()
        .map(|contract| contract.get("native").unwrap_or(&Value::Null))
        .collect();
    let mut native = common(&natives, &[]);
    native.insert("declarations".into(), json!(contracts));
    contract.insert("native".into(), Value::Object(native));
    entity["data"] = json!({"signature": lines.join("\n"), "contract": contract});
    let evidence: Vec<Value> = declarations
        .iter()
        .flat_map(|declaration| declaration.evidence.iter().cloned())
        .collect();
    if !evidence.is_empty() {
        entity["evidence"] = json!(evidence);
    }
}

fn location(symbol: &Value) -> Option<(String, u64, u64)> {
    let location = &symbol["location"];
    Some((
        location["uri"].as_str()?.to_owned(),
        location["position"]["line"].as_u64()?,
        location["position"]["character"].as_u64()?,
    ))
}

/// The fields of the first object that every object has with the same value,
/// and the first one's `kept` fields whatever the others have.
fn common(objects: &[&Value], kept: &[&str]) -> Map<String, Value> {
    let Some(first) = objects[0].as_object() else {
        return Map::new();
    };
    first
        .iter()
        .filter(|(key, value)| kept.contains(&key.as_str()) || objects.iter().all(|other| other.get(key.as_str()) == Some(value)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}
