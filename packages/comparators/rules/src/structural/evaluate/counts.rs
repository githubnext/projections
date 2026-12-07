//! Each named selector's matched count, and its globs that matched nothing.

use super::Subject;
use crate::structural::glob::Glob;
use crate::structural::model::DataMatch;
use serde_json::{Value, json};

impl Subject<'_> {
    /// Each named selector's matched count, and the globs in it that matched nothing.
    pub fn selector_counts(&self) -> Value {
        let mut out = serde_json::Map::new();
        for named in &self.file.entity_selectors {
            let matched = self.named_entity(&named.name);
            let selector = &named.selector;
            let mut unmatched = Vec::new();
            let candidates: Vec<&Value> = self
                .entities
                .iter()
                .filter(|entity| {
                    selector
                        .kind
                        .as_ref()
                        .is_none_or(|kinds| kinds.iter().any(|kind| entity["kind"] == kind.as_str()))
                })
                .collect();
            let mut check = |field: &str, globs: &Option<Vec<Glob>>, value: &dyn Fn(&Value) -> Option<String>| {
                for glob in globs.iter().flatten() {
                    if !candidates
                        .iter()
                        .any(|entity| value(entity).is_some_and(|value| glob.matches(&value)))
                    {
                        unmatched.push(json!({"field": field, "glob": glob.text}));
                    }
                }
            };
            check("name", &selector.name, &|entity| entity["data"]["name"].as_str().map(str::to_owned));
            check("path", &selector.path, &|entity| entity["data"]["path"].as_str().map(str::to_owned));
            check("id", &selector.id, &|entity| entity["id"].as_str().map(str::to_owned));
            for (field, expected) in &selector.data {
                if let DataMatch::Glob(glob) = expected
                    && !candidates
                        .iter()
                        .any(|entity| entity["data"][field].as_str().is_some_and(|value| glob.matches(value)))
                {
                    unmatched.push(json!({"field": format!("data.{field}"), "glob": glob.text}));
                }
            }
            let mut entry = json!({"collection": "entities", "description": named.description, "unmatchedGlobs": unmatched});
            match matched {
                Ok(matched) => entry["matched"] = json!(matched.iter().filter(|&&yes| yes).count()),
                Err(error) => entry["error"] = json!(error),
            }
            out.insert(named.name.clone(), entry);
        }
        for named in &self.file.relationship_selectors {
            let mut entry = json!({"collection": "relationships", "description": named.description, "unmatchedGlobs": []});
            match self.named_relationship(&named.name) {
                Ok(matched) => entry["matched"] = json!(matched.iter().filter(|&&yes| yes).count()),
                Err(error) => entry["error"] = json!(error),
            }
            out.insert(named.name.clone(), entry);
        }
        Value::Object(out)
    }
}
