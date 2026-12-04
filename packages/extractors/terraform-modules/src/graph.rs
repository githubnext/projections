//! The graph of a repository's modules: declarations as entities, joined by the references between them.

use crate::configuration::{Configuration, Declaration, Kind, Module};
use projections_extractor_sdk::{extraction, relationship};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Where Terraform finds a provider whose source a module doesn't name: `hashicorp/<name>` on its registry.
const REGISTRY: &str = "registry.terraform.io";

/// A declaration's entity ID: its address in the root module (as in a plan),
/// else prefixed by its module's directory (`modules/flow-log:aws_flow_log.this`).
pub(crate) fn entity_id(directory: &str, address: &str) -> String {
    if directory == "." {
        address.to_owned()
    } else {
        format!("{directory}:{address}")
    }
}

/// A module directory's entity ID.
pub(crate) fn module_id(directory: &str) -> String {
    format!("module:{directory}")
}

pub(crate) fn graph(configuration: &Configuration) -> Value {
    let mut entities: BTreeMap<String, Value> = BTreeMap::new();
    let mut edges: Vec<Value> = vec![];
    let mut linker = Linker {
        configuration,
        links: BTreeMap::new(),
        unresolved: 0,
    };
    for module in configuration.modules.values() {
        let boundary = module_id(&module.directory);
        entities.insert(boundary.clone(), module_entity(module));
        for declaration in module.declarations.values() {
            let id = entity_id(&module.directory, &declaration.address);
            entities.insert(id.clone(), entity(module, declaration));
            edges.push(relationship("contains", &boundary, &id));
            linker.declaration(module, declaration);
        }
        moves(module, &mut entities);
    }
    let unresolved = linker.unresolved;
    edges.extend(linker.links.into_iter().map(edge));
    let relationships = relationships(&entities, edges);
    let mut metadata = json!({
        "source": "Terraform configuration (.tf files)",
        "planned": false,
        "modules": configuration.modules.len(),
        "unresolvedReferences": unresolved,
        "limitations": [
            "This is what the code declares, not what a plan would change: count, for_each and conditions aren't evaluated, so each block is one entity however many instances it makes.",
            "Values are the expressions as written; literal strings under secret-sounding names, and sensitive variables' defaults, are replaced.",
            "References to a module call's outputs and arguments are followed into the called module when its source is a local directory the extraction reads.",
            "JSON configuration files (.tf.json) and override files are not read."
        ]
    });
    if !configuration.skipped.is_empty() {
        metadata["skipped"] = json!(configuration.skipped);
    }
    extraction(
        "architecture/v0",
        entities.into_values().collect(),
        relationships.into_values().collect(),
        Some(metadata),
    )
}

fn module_entity(module: &Module) -> Value {
    let directory = &module.directory;
    let label = if directory == "." { "root module" } else { directory.as_str() };
    let mut data = json!({"directory": directory});
    if !module.settings.is_empty() {
        data["values"] = json!(module.settings);
    }
    json!({"id": module_id(directory), "kind": "module", "label": label, "data": data, "confidence": "authoritative"})
}

fn entity(module: &Module, declaration: &Declaration) -> Value {
    let mut data = Map::new();
    data.insert("address".into(), json!(declaration.address));
    data.insert("module".into(), json!(module.directory));
    if let Some(resource_type) = &declaration.resource_type {
        data.insert("type".into(), json!(resource_type));
    }
    if let Some(provider) = &declaration.provider {
        let source = module
            .providers
            .get(provider)
            .cloned()
            .unwrap_or_else(|| format!("hashicorp/{provider}"));
        let source = if source.split('/').count() == 2 {
            format!("{REGISTRY}/{source}")
        } else {
            source
        };
        data.insert("provider".into(), json!(source.to_lowercase()));
    }
    if declaration.kind == Kind::ModuleCall {
        for key in ["source", "version"] {
            if let Some(value) = declaration.values.get(key) {
                data.insert(key.into(), json!(unquoted(value)));
            }
        }
        if let Some(local) = local_module(module, declaration) {
            data.insert("localModule".into(), json!(local));
        }
    }
    if !declaration.values.is_empty() {
        data.insert("values".into(), json!(declaration.values));
    }
    json!({
        "id": entity_id(&module.directory, &declaration.address),
        "kind": declaration.kind.entity_kind(),
        "label": declaration.name,
        "data": data,
        "confidence": "authoritative",
        "evidence": [{"kind": "file", "source": declaration.file, "location": {"line": declaration.line}}],
    })
}

/// A string literal's text without its quotes; other expressions as written.
fn unquoted(text: &str) -> String {
    serde_json::from_str::<String>(text).unwrap_or_else(|_| text.to_owned())
}

/// The directory a module call's local source (`./modules/x`, `../../`) names, relative to the repository.
fn local_module(module: &Module, declaration: &Declaration) -> Option<String> {
    let source = unquoted(declaration.values.get("source")?);
    if !(source.starts_with("./") || source.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<&str> = if module.directory == "." {
        vec![]
    } else {
        module.directory.split('/').collect()
    };
    for part in source.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(if parts.is_empty() { ".".to_owned() } else { parts.join("/") })
}

/// A `moved` block gives the declaration it moves to its former address, when nothing declares that address still.
fn moves(module: &Module, entities: &mut BTreeMap<String, Value>) {
    for (to, from) in &module.moved {
        // Instance keys (`aws_x.y[0]`) name instances, which have no entities of their own.
        if to.contains('[') || from.contains('[') || to == from || module.declarations.contains_key(from) {
            continue;
        }
        if module.declarations.contains_key(to) {
            let id = entity_id(&module.directory, to);
            let previous = entity_id(&module.directory, from);
            entities.get_mut(&id).unwrap()["previousIds"] = json!([previous]);
        }
    }
}

/// Resolves declarations' references to the declarations they name.
struct Linker<'a> {
    configuration: &'a Configuration,
    /// (from, to) → (attributes, explicit)
    links: BTreeMap<(String, String), (BTreeSet<String>, bool)>,
    unresolved: usize,
}

impl<'a> Linker<'a> {
    fn declaration(&mut self, module: &Module, declaration: &Declaration) {
        let from = entity_id(&module.directory, &declaration.address);
        let mut seen = BTreeSet::new();
        for reference in &declaration.uses {
            match self.resolve(module, &reference.path) {
                Some(Some(to)) => {
                    self.link(&from, &to, reference.attribute.as_deref());
                    // A module call's output, followed into a local module: the call depends on it.
                    if reference.path[0] == "module"
                        && let Some(output) = reference.path.get(2)
                    {
                        self.output(module, &reference.path[1], output);
                    }
                }
                Some(None) => {}
                None => {
                    if seen.insert(reference.path.join(".")) {
                        self.unresolved += 1;
                    }
                }
            }
        }
        if declaration.kind == Kind::ModuleCall
            && let Some(target) = self.local(module, declaration)
        {
            for argument in &declaration.arguments {
                let variable = format!("var.{argument}");
                if target.declarations.contains_key(&variable) {
                    self.link(&from, &entity_id(&target.directory, &variable), Some(argument));
                } else {
                    self.unresolved += 1;
                }
            }
        }
    }

    /// The module a call's local source names, when the extraction reads it.
    fn local(&self, module: &Module, call: &Declaration) -> Option<&'a Module> {
        let configuration: &'a Configuration = self.configuration;
        configuration.modules.get(&local_module(module, call)?)
    }

    /// Links `module.<call>` to the called local module's `<output>`.
    fn output(&mut self, module: &Module, call: &str, output: &str) {
        let Some(declaration) = module.declarations.get(&format!("module.{call}")) else {
            return;
        };
        let from = entity_id(&module.directory, &declaration.address);
        if let Some(target) = self.local(module, declaration) {
            let address = format!("output.{output}");
            if target.declarations.contains_key(&address) {
                self.link(&from, &entity_id(&target.directory, &address), None);
            } else {
                self.unresolved += 1;
            }
        }
    }

    /// The entity a reference names: `Some(Some(id))` when the module declares
    /// it, `Some(None)` for a name that isn't a declaration's (a provider, a
    /// `for` variable of a nested scope), `None` for an undeclared variable,
    /// local, module call or data source.
    fn resolve(&self, module: &Module, path: &[String]) -> Option<Option<String>> {
        let name = |index: usize| path.get(index).map(String::as_str);
        let address = match path[0].as_str() {
            "var" => format!("var.{}", name(1)?),
            "local" => format!("local.{}", name(1)?),
            "module" => format!("module.{}", name(1)?),
            "data" => format!("data.{}.{}", name(1)?, name(2)?),
            resource_type => {
                let address = format!("{resource_type}.{}", name(1)?);
                return Some(
                    module
                        .declarations
                        .get(&address)
                        .filter(|declaration| declaration.kind == Kind::Resource)
                        .map(|_| entity_id(&module.directory, &address)),
                );
            }
        };
        module
            .declarations
            .contains_key(&address)
            .then(|| Some(entity_id(&module.directory, &address)))
    }

    fn link(&mut self, from: &str, to: &str, attribute: Option<&str>) {
        if from == to {
            return;
        }
        let entry = self.links.entry((from.to_owned(), to.to_owned())).or_default();
        match attribute {
            Some(attribute) => {
                entry.0.insert(attribute.to_owned());
            }
            None => entry.1 = true,
        }
    }
}

fn edge(((from, to), (attributes, explicit)): ((String, String), (BTreeSet<String>, bool))) -> Value {
    let mut edge = relationship("references", &from, &to);
    edge["confidence"] = json!("derived");
    let mut data = Map::new();
    if !attributes.is_empty() {
        data.insert("attributes".into(), json!(attributes));
    }
    if explicit {
        data.insert("dependsOn".into(), json!(true));
    }
    edge["data"] = Value::Object(data);
    edge
}

/// The relationships by ID; a moved declaration's relationships move with it:
/// the same relationship under its endpoints' former IDs.
fn relationships(entities: &BTreeMap<String, Value>, edges: Vec<Value>) -> BTreeMap<String, Value> {
    let previous: BTreeMap<&str, &str> = entities
        .values()
        .filter_map(|entity| Some((entity["id"].as_str()?, entity["previousIds"][0].as_str()?)))
        .collect();
    let mut relationships: BTreeMap<String, Value> = BTreeMap::new();
    for mut edge in edges {
        let (from, to) = (edge["from"].as_str().unwrap(), edge["to"].as_str().unwrap());
        if previous.contains_key(from) || previous.contains_key(to) {
            let kind = edge["kind"].as_str().unwrap();
            let former = relationship(
                kind,
                previous.get(from).copied().unwrap_or(from),
                previous.get(to).copied().unwrap_or(to),
            );
            edge["previousIds"] = json!([former["id"]]);
        }
        let id = edge["id"].as_str().unwrap().to_owned();
        relationships.entry(id).or_insert(edge);
    }
    relationships
}
