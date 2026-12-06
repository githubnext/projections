//! Which entities and relationships a selector matches.

use super::{Matched, Subject, Violation, code};
use crate::structural::cel::run;
use crate::structural::glob::Glob;
use crate::structural::model::*;
use cel::Value as Cel;
use serde_json::Value;
use std::rc::Rc;

/// The relationships a selection chooses, and which entities its `from` and `to` match.
pub(super) type Selected = (Vec<bool>, Option<Rc<Vec<bool>>>, Option<Rc<Vec<bool>>>);

impl Subject<'_> {
    /// The string a glob field compares with, or an error for a list or an object.
    pub(super) fn text_field<'v>(&self, item: &'v Value, field: &str, selector: &str) -> Result<Option<&'v str>, String> {
        match item["data"].get(field) {
            Some(Value::String(text)) => Ok(Some(text)),
            Some(Value::Array(_) | Value::Object(_)) => Err(format!(
                "Selector field `{selector}` compares with `data.{field}`, which holds a list or an object at {}; judge it with `values` or `where`",
                code(item["id"].as_str().unwrap_or_default())
            )),
            _ => Ok(None),
        }
    }

    pub(super) fn data_matches(&self, item: &Value, data: &[(String, DataMatch)]) -> Result<bool, String> {
        for (field, expected) in data {
            let value = item["data"].get(field);
            if matches!(value, Some(Value::Array(_) | Value::Object(_))) {
                return Err(format!(
                    "Selector field `data.{field}` holds a list or an object at {}; judge it with `values` or `where`",
                    code(item["id"].as_str().unwrap_or_default())
                ));
            }
            let matched = match (expected, value) {
                (DataMatch::Glob(glob), Some(Value::String(text))) => glob.matches(text),
                (DataMatch::Exact(Value::Number(a)), Some(Value::Number(b))) => a.as_f64() == b.as_f64(),
                (DataMatch::Exact(a), Some(b)) => a == b,
                _ => false,
            };
            if !matched {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn predicate(&self, expression: &Expression, variables: &[(&str, &Cel)]) -> Result<bool, String> {
        match run(&self.scope, variables, expression)? {
            Cel::Bool(value) => Ok(value),
            other => Err(format!("`{}` returned {:?}, not a bool", expression.source, other.type_of())),
        }
    }

    pub(super) fn globs(&self, globs: &Option<Vec<Glob>>, value: Option<&str>) -> bool {
        match globs {
            None => true,
            Some(globs) => value.is_some_and(|value| globs.iter().any(|glob| glob.matches(value))),
        }
    }

    pub(super) fn entity_ref(&self, selector: &Ref<EntitySelector>) -> Matched {
        match selector {
            Ref::Named(name) => self.named_entity(name),
            Ref::Inline(selector) => self.entities_matching(selector).map(Rc::new),
        }
    }

    pub(super) fn named_entity(&self, name: &str) -> Matched {
        if let Some(matched) = self.named_entities.borrow().get(name) {
            return Ok(matched.clone());
        }
        let selector = self.file.entity_selector(name).expect("references resolve when the file loads");
        let matched = Rc::new(self.entities_matching(selector)?);
        self.named_entities.borrow_mut().insert(name.to_owned(), matched.clone());
        Ok(matched)
    }

    pub(super) fn entities_matching(&self, selector: &EntitySelector) -> Result<Vec<bool>, String> {
        let within = selector.within.as_deref().map(|name| self.named_entity(name)).transpose()?;
        let not = selector.not.as_ref().map(|not| self.entity_ref(not)).transpose()?;
        let mut matched = Vec::with_capacity(self.entities.len());
        for (index, entity) in self.entities.iter().enumerate() {
            let mut yes = within.as_ref().is_none_or(|within| within[index]) && not.as_ref().is_none_or(|not| !not[index]);
            if yes && let Some(kinds) = &selector.kind {
                yes = kinds.iter().any(|kind| entity["kind"] == kind.as_str());
            }
            if yes {
                // `name` and `path` are read only when the selector constrains them.
                yes = (selector.name.is_none() || self.globs(&selector.name, self.text_field(entity, "name", "name")?))
                    && (selector.path.is_none() || self.globs(&selector.path, self.text_field(entity, "path", "path")?))
                    && self.globs(&selector.id, entity["id"].as_str())
                    && self.data_matches(entity, &selector.data)?;
            }
            if yes && let Some(predicate) = &selector.predicate {
                yes = self.predicate(predicate, &[("item", &self.entity_values[index])])?;
            }
            matched.push(yes);
        }
        Ok(matched)
    }

    pub(super) fn relationship_ref(&self, selector: &Ref<RelationshipSelector>) -> Matched {
        match selector {
            Ref::Named(name) => self.named_relationship(name),
            Ref::Inline(selector) => self.relationships_matching(selector).map(Rc::new),
        }
    }

    pub(super) fn named_relationship(&self, name: &str) -> Matched {
        if let Some(matched) = self.named_relationships.borrow().get(name) {
            return Ok(matched.clone());
        }
        let selector = self
            .file
            .relationship_selector(name)
            .expect("references resolve when the file loads");
        let matched = Rc::new(self.relationships_matching(selector)?);
        self.named_relationships.borrow_mut().insert(name.to_owned(), matched.clone());
        Ok(matched)
    }

    pub(super) fn relationships_matching(&self, selector: &RelationshipSelector) -> Result<Vec<bool>, String> {
        let within = selector.within.as_deref().map(|name| self.named_relationship(name)).transpose()?;
        let not = selector.not.as_ref().map(|not| self.relationship_ref(not)).transpose()?;
        let mut matched = Vec::with_capacity(self.relationships.len());
        for (index, relationship) in self.relationships.iter().enumerate() {
            let mut yes = within.as_ref().is_none_or(|within| within[index]) && not.as_ref().is_none_or(|not| !not[index]);
            if yes && let Some(kinds) = &selector.kind {
                yes = kinds.iter().any(|kind| relationship["kind"] == kind.as_str());
            }
            if yes {
                yes = self.data_matches(relationship, &selector.data)?;
            }
            if yes && let Some(predicate) = &selector.predicate {
                let item = crate::value::item_to_cel(relationship);
                let (from, to) = self.end_values(relationship);
                yes = self.predicate(predicate, &[("item", &item), ("from", &from), ("to", &to)])?;
            }
            matched.push(yes);
        }
        Ok(matched)
    }

    pub(super) fn end_values(&self, relationship: &Value) -> (Cel, Cel) {
        match self.ends(relationship) {
            Some((from, to)) => (self.entity_values[from].clone(), self.entity_values[to].clone()),
            None => (Cel::Null, Cel::Null),
        }
    }

    /// The relationships a selection chooses, and its ends' matches.
    pub(super) fn selection(&self, selection: &Selection) -> Result<Selected, String> {
        let from = selection.from.as_ref().map(|from| self.entity_ref(from)).transpose()?;
        let to = selection.to.as_ref().map(|to| self.entity_ref(to)).transpose()?;
        let via = selection.via.as_ref().map(|via| self.relationship_ref(via)).transpose()?;
        let selected = self
            .relationships
            .iter()
            .enumerate()
            .map(|(index, relationship)| {
                via.as_ref().is_none_or(|via| via[index])
                    && self.ends(relationship).is_some_and(|(source, target)| {
                        from.as_ref().is_none_or(|from| from[source]) && to.as_ref().is_none_or(|to| to[target])
                    })
            })
            .collect();
        Ok((selected, from, to))
    }

    pub(super) fn ends_matched(from: &Option<Rc<Vec<bool>>>, to: &Option<Rc<Vec<bool>>>) -> bool {
        [from, to].into_iter().flatten().all(|matched| matched.iter().any(|&yes| yes))
    }

    /// Whether a violation's relationships all match an exception's `via`.
    pub fn within(&self, via: &Ref<RelationshipSelector>, violation: &Violation) -> Result<bool, String> {
        let matched = self.relationship_ref(via)?;
        Ok(violation.indexes.iter().all(|&index| matched[index]))
    }
}
