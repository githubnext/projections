//! Walking the crate's public modules and emitting entities and containment.

use super::contract::api_contract;
use super::rustdoc::{inner, key, public};
use anyhow::Result;
use projections_extractor_sdk::relationship;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One crate's rustdoc JSON: the documented crate's, or a dependency's whose glob re-exports it expands.
pub(super) struct Document<'a> {
    /// The crate's name, as other crates' `external_crates` know it.
    pub(super) name: &'a str,
    pub(super) root: String,
    pub(super) index: &'a Map<String, Value>,
    pub(super) paths: Option<&'a Map<String, Value>>,
    pub(super) external_crates: Option<&'a Map<String, Value>>,
}

pub(super) struct Builder<'a> {
    /// The documented crate's rustdoc JSON first, then its dependencies'.
    pub(super) documents: Vec<Document<'a>>,
    /// The document whose items are being read: item IDs are only unique within one.
    pub(super) current: usize,
    pub(super) base: &'a str,
    /// Local items reachable through public paths, for sealed-trait detection.
    pub(super) reachable: BTreeSet<String>,
    pub(super) entities: BTreeMap<String, Value>,
    pub(super) relationships: Vec<Value>,
    /// The entity ID each item was first emitted as; later paths re-export it.
    pub(super) emitted: BTreeMap<String, String>,
    /// What the extraction can't show, such as a glob re-export of a crate without rustdoc JSON.
    pub(super) limitations: BTreeSet<String>,
}

/// An item being emitted: its entity ID, its parent's, its name, the item and its inner value.
pub(super) struct Declaration<'d> {
    pub(super) id: &'d str,
    pub(super) parent: &'d str,
    pub(super) name: &'d str,
    pub(super) item: &'d Value,
    pub(super) value: &'d Value,
}

impl<'a> Builder<'a> {
    pub(super) fn item(&self, id: &str) -> Option<&'a Value> {
        self.documents[self.current].index.get(id)
    }

    pub(super) fn paths(&self) -> Option<&'a Map<String, Value>> {
        self.documents[self.current].paths
    }

    /// An item ID unique across documents.
    pub(super) fn scoped(&self, id: &str) -> String {
        match self.current {
            0 => id.to_owned(),
            document => format!("{document}:{id}"),
        }
    }

    /// Runs `read` with `document` as the current one.
    pub(super) fn within<T>(&mut self, document: usize, read: impl FnOnce(&mut Self) -> T) -> T {
        let previous = std::mem::replace(&mut self.current, document);
        let result = read(self);
        self.current = previous;
        result
    }

    /// Another crate's item `id` (from the current document's `paths`) in that
    /// crate's loaded document: the document and the item's ID there. `None`
    /// names the crate when its document isn't loaded.
    fn external(&self, id: &str) -> Result<(usize, String), Option<&'a str>> {
        let known = self.paths().and_then(|paths| paths.get(id)).ok_or(None)?;
        if known["crate_id"] == 0 {
            return Err(None);
        }
        let name = self.documents[self.current]
            .external_crates
            .and_then(|crates| crates.get(&key(&known["crate_id"]).ok()?))
            .and_then(|external| external["name"].as_str())
            .or_else(|| known["path"][0].as_str())
            .ok_or(None)?;
        let Some((document, loaded)) = self.documents.iter().enumerate().find(|(_, document)| document.name == name) else {
            return Err(Some(name));
        };
        // `paths` holds each item's defining path, which its own crate's document has too.
        loaded
            .paths
            .into_iter()
            .flatten()
            .find(|(other, entry)| {
                entry["crate_id"] == 0
                    && entry["path"] == known["path"]
                    && entry["kind"] == known["kind"]
                    && loaded.index.contains_key(other.as_str())
            })
            .map(|(other, _)| (document, other.clone()))
            .ok_or(Some(name))
    }

    pub(super) fn local(&self, id: &Value) -> bool {
        key(id).ok().and_then(|id| self.item(&id)).is_some_and(|item| item["crate_id"] == 0)
    }

    /// Marks every public item reachable from a module.
    pub(super) fn reach(&mut self, id: &str, visiting: &mut BTreeSet<String>) {
        if !visiting.insert(id.to_owned()) {
            return;
        }
        let Some(item) = self.item(id) else {
            return;
        };
        self.reachable.insert(self.scoped(id));
        if let Some(("module", module)) = inner(item) {
            for child in module["items"].as_array().into_iter().flatten() {
                let Ok(child) = key(child) else { continue };
                let Some(child_item) = self.item(&child) else {
                    continue;
                };
                match inner(child_item) {
                    Some(("use", target)) if public(child_item) => {
                        if let Ok(target) = key(&target["id"]) {
                            self.reach(&target, visiting);
                        }
                    }
                    _ if public(child_item) => self.reach(&child, visiting),
                    _ => {}
                }
            }
        }
    }

    fn evidence(&self, item: &Value) -> Option<Value> {
        let file = item["span"]["filename"].as_str()?;
        let line = item["span"]["begin"][0].as_u64()?;
        if file.starts_with('/') || file.contains("..") {
            return None;
        }
        let source = if self.base == "." {
            file.to_owned()
        } else {
            format!("{}/{file}", self.base)
        };
        Some(json!([{"kind": "source", "source": source, "location": {"line": line}}]))
    }

    pub(super) fn entity(&mut self, id: &str, kind: &str, label: &str, signature: String, contract: Value, item: &Value) {
        let mut entity = json!({"id": id, "kind": kind, "label": label,
            "data": {"signature": signature, "contract": contract}, "confidence": "authoritative"});
        if let Some(evidence) = self.evidence(item) {
            entity["evidence"] = evidence;
        }
        self.entities.insert(id.to_owned(), entity);
    }

    pub(super) fn contains(&mut self, parent: &str, child: &str) {
        self.relationships.push(relationship("contains", parent, child));
    }

    /// A re-export entity at `parent`, of `source`.
    fn re_export(&mut self, id: &str, parent: &str, name: &str, source: &str, item: &Value) {
        self.entity(
            id,
            "re-export",
            name,
            format!("pub use {source};"),
            api_contract("re-export", "re-export", json!({"source": source})),
            item,
        );
        self.contains(parent, id);
    }

    pub(super) fn module(&mut self, module: &Value, parent: &str, path: &str, visiting: &mut BTreeSet<String>) -> Result<()> {
        self.members(module, parent, path, visiting, &BTreeSet::new())
    }

    /// A module's public items at `path`, except the `shadowed` names: a name a
    /// module declares or imports by name hides a glob import's item of that name.
    fn members(
        &mut self,
        module: &Value,
        parent: &str,
        path: &str,
        visiting: &mut BTreeSet<String>,
        shadowed: &BTreeSet<String>,
    ) -> Result<()> {
        let Some(("module", inner)) = self::inner(module) else {
            return Ok(());
        };
        let mut children = Vec::new();
        for child in inner["items"].as_array().into_iter().flatten() {
            let child = key(child)?;
            if let Some(item) = self.item(&child) {
                children.push((child, item));
            }
        }
        let named: BTreeSet<String> = children
            .iter()
            .filter_map(|(_, item)| match self::inner(item) {
                Some(("use", target)) if target["is_glob"] == true => None,
                Some(("use", target)) => target["name"].as_str(),
                _ => item["name"].as_str(),
            })
            .map(str::to_owned)
            .collect();
        for (child, item) in children {
            if !public(item) {
                continue;
            }
            if let Some(("use", target)) = self::inner(item) {
                if target["is_glob"] == true {
                    let hidden = shadowed.union(&named).cloned().collect();
                    self.glob(item, target, parent, path, visiting, &hidden)?;
                } else if !shadowed.contains(target["name"].as_str().unwrap_or_default()) {
                    self.import(item, target, parent, path, visiting)?;
                }
                continue;
            }
            let name = item["name"].as_str().unwrap_or_default().to_owned();
            if !shadowed.contains(&name) {
                self.declare(&child, item, &name, parent, path, visiting)?;
            }
        }
        Ok(())
    }

    /// A public glob `use`: the target module's items, from this crate or a
    /// dependency whose rustdoc JSON is loaded, at `path`, as rustdoc shows them.
    fn glob(
        &mut self,
        item: &Value,
        target: &Value,
        parent: &str,
        path: &str,
        visiting: &mut BTreeSet<String>,
        shadowed: &BTreeSet<String>,
    ) -> Result<()> {
        let Ok(target_id) = key(&target["id"]) else {
            return Ok(());
        };
        let (document, module_id) = match self.item(&target_id) {
            Some(_) => (self.current, target_id),
            None => match self.external(&target_id) {
                Ok(found) => found,
                Err(missing) => {
                    if let Some(name) = missing {
                        let source = target["source"].as_str().unwrap_or(name);
                        self.re_export(&format!("rust:{path}::*"), parent, "*", &format!("{source}::*"), item);
                        self.limitations.insert(format!(
                            "`pub use {source}::*` in `{path}` is not expanded: no rustdoc JSON for crate `{name}`"
                        ));
                    }
                    return Ok(());
                }
            },
        };
        self.within(document, |builder| {
            let Some(module) = builder.item(&module_id) else {
                return Ok(());
            };
            if visiting.insert(builder.scoped(&module_id)) {
                builder.members(module, parent, path, visiting, shadowed)?;
            }
            Ok(())
        })
    }

    /// A public named `use`: a local item, an item of a dependency whose rustdoc
    /// JSON is loaded, or a re-export of another crate's item.
    fn import(&mut self, item: &Value, target: &Value, parent: &str, path: &str, visiting: &mut BTreeSet<String>) -> Result<()> {
        let name = target["name"].as_str().unwrap_or_default();
        let source = target["source"].as_str().unwrap_or(name);
        let target_id = key(&target["id"]).ok();
        if let Some(id) = target_id.as_deref()
            && let Some(target_item) = self.item(id)
            && target_item["crate_id"] == 0
        {
            return self.declare(id, target_item, name, parent, path, visiting);
        }
        if let Some((document, id)) = target_id.as_deref().and_then(|id| self.external(id).ok()) {
            return self.within(document, |builder| match builder.item(&id) {
                Some(target_item) => builder.declare(&id, target_item, name, parent, path, visiting),
                None => Ok(()),
            });
        }
        let id = format!("rust:{path}::{name}");
        self.re_export(&id, parent, name, source, item);
        Ok(())
    }

    /// Emits an item at `path::name`, or a re-export when another path already has it.
    fn declare(
        &mut self,
        item_id: &str,
        item: &Value,
        name: &str,
        parent: &str,
        path: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Result<()> {
        let full = format!("{path}::{name}");
        let id = format!("rust:{full}");
        let scoped = self.scoped(item_id);
        if let Some(first) = self.emitted.get(&scoped).cloned() {
            if first != id {
                let target = first.trim_start_matches("rust:").to_owned();
                self.re_export(&id, parent, name, &target, item);
            }
            return Ok(());
        }
        self.emitted.insert(scoped.clone(), id.clone());
        let Some((kind, value)) = inner(item) else {
            return Ok(());
        };
        let declaration = Declaration {
            id: &id,
            parent,
            name,
            item,
            value,
        };
        match kind {
            "module" => {
                self.entity(
                    &id,
                    "module",
                    name,
                    format!("pub mod {name}"),
                    api_contract("module", "module", json!({})),
                    item,
                );
                self.contains(parent, &id);
                if visiting.insert(scoped) {
                    self.module(item, &id, &full, visiting)?;
                }
            }
            "struct" | "union" => self.structure(&declaration, kind)?,
            "enum" => self.enumeration(&declaration)?,
            "trait" => self.r#trait(&declaration)?,
            "function" => self.function_item(&declaration),
            "constant" => self.constant(&declaration),
            "static" => self.static_item(&declaration),
            "type_alias" => self.type_alias(&declaration),
            "macro" | "proc_macro" => self.macro_item(&declaration, kind),
            _ => {}
        }
        Ok(())
    }
}
