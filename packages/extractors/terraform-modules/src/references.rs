//! The references between declarations, resolved to the entities they name.

use crate::configuration::{Configuration, Declaration, Kind, Module};
use crate::graph::{entity_id, local_module};
use projections_extractor_sdk::relationship;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Resolves declarations' references to the declarations they name.
pub(crate) struct Linker<'a> {
    pub configuration: &'a Configuration,
    /// (from, to) → (attributes, explicit)
    pub links: BTreeMap<(String, String), (BTreeSet<String>, bool)>,
    pub unresolved: usize,
}

impl<'a> Linker<'a> {
    pub(crate) fn declaration(&mut self, module: &Module, declaration: &Declaration) {
        let from = entity_id(&module.directory, &declaration.address);
        let mut seen = BTreeSet::new();
        for reference in &declaration.uses {
            match self.resolve(module, &reference.path) {
                Some(Some(to)) => {
                    self.link(&from, &to, reference.attribute.as_deref(), reference.attribute.is_none());
                    // A module call's output (or its whole result), followed into a local module: the call depends on it.
                    if reference.path[0] == "module" {
                        self.output(module, &reference.path[1], reference.path.get(2).map(String::as_str));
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
                    self.link(&from, &entity_id(&target.directory, &variable), Some(argument), false);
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

    /// Links `module.<call>` to the called local module's `<output>`, or to every
    /// output it declares when the reference reads the call's whole result.
    fn output(&mut self, module: &Module, call: &str, output: Option<&str>) {
        let Some(declaration) = module.declarations.get(&format!("module.{call}")) else {
            return;
        };
        let from = entity_id(&module.directory, &declaration.address);
        let Some(target) = self.local(module, declaration) else {
            return;
        };
        let Some(output) = output else {
            for output in target.declarations.values().filter(|declaration| declaration.kind == Kind::Output) {
                self.link(&from, &entity_id(&target.directory, &output.address), None, false);
            }
            return;
        };
        let address = format!("output.{output}");
        if target.declarations.contains_key(&address) {
            self.link(&from, &entity_id(&target.directory, &address), None, false);
        } else {
            self.unresolved += 1;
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

    /// Records a reference from `from` to `to`: through `attribute`, and `explicit` for `depends_on`.
    fn link(&mut self, from: &str, to: &str, attribute: Option<&str>, explicit: bool) {
        if from == to {
            return;
        }
        let entry = self.links.entry((from.to_owned(), to.to_owned())).or_default();
        if let Some(attribute) = attribute {
            entry.0.insert(attribute.to_owned());
        }
        entry.1 |= explicit;
    }
}

pub(crate) fn edge(((from, to), (attributes, explicit)): ((String, String), (BTreeSet<String>, bool))) -> Value {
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
