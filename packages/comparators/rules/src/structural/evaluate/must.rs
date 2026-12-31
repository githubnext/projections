//! `must`: a CEL expression holds for each selected item.

use super::{Evaluation, Subject, Violation};
use crate::structural::cel::run;
use crate::structural::model::*;
use cel::Value as Cel;
use projections_engine::utf16_cmp;
use serde_json::json;
use std::collections::HashMap;

impl Subject<'_> {
    pub(super) fn must(
        &self,
        rule: &Rule,
        select: &MustSelect,
        expression: &Expression,
        evaluation: &mut Evaluation,
    ) -> Result<(), String> {
        let partial = !evaluation.gaps.is_empty();
        let message = rule.message.as_ref().expect("must has a message");
        let text = |variables: &[(&str, &Cel)]| -> Result<String, String> {
            match run(&self.scope, variables, message)? {
                Cel::String(text) if text.trim().is_empty() => {
                    Err(format!("The rule's message `{}` returned an empty string", message.source))
                }
                Cel::String(text) => Ok(text.as_ref().clone()),
                other => Err(format!("The rule's message returned {:?}, not a string", other.type_of())),
            }
        };
        match select {
            MustSelect::Entities(selector) => {
                let matched = self.entity_ref(selector)?;
                for index in (0..self.entities.len()).filter(|&index| matched[index]) {
                    evaluation.selected += 1;
                    let item = &self.entity_values[index];
                    if self.predicate(expression, &[("item", item)])? {
                        evaluation.conforming += 1;
                    } else if partial {
                        evaluation.inconclusive += 1;
                    } else {
                        let id = self.entity_id(index).to_owned();
                        evaluation.violations.push(Violation {
                            keys: json!({"entity": id}),
                            message: text(&[("item", item)])?,
                            words: None,
                            entities: vec![id],
                            relationships: Vec::new(),
                            indexes: Vec::new(),
                        });
                    }
                }
                evaluation.violations.sort_by(|a, b| {
                    utf16_cmp(
                        a.keys["entity"].as_str().unwrap_or_default(),
                        b.keys["entity"].as_str().unwrap_or_default(),
                    )
                });
            }
            MustSelect::Relationships(selection) => {
                let (selected, from, to) = self.selection(selection)?;
                evaluation.ends_matched = Self::ends_matched(&from, &to);
                let mut failing = vec![false; self.relationships.len()];
                let mut messages: HashMap<(usize, usize), String> = HashMap::new();
                for (index, relationship) in self.relationships.iter().enumerate().filter(|(index, _)| selected[*index]) {
                    evaluation.selected += 1;
                    let item = crate::value::item_to_cel(relationship);
                    let (source, target) = self.ends(relationship).expect("selected relationships have ends");
                    let variables = [
                        ("item", &item),
                        ("from", &self.entity_values[source]),
                        ("to", &self.entity_values[target]),
                    ];
                    if self.predicate(expression, &variables)? {
                        evaluation.conforming += 1;
                    } else if partial {
                        evaluation.inconclusive += 1;
                    } else {
                        failing[index] = true;
                        if let std::collections::hash_map::Entry::Vacant(entry) = messages.entry((source, target)) {
                            entry.insert(text(&variables)?);
                        }
                    }
                }
                for ((source, target), indexes) in self.pairs(&failing) {
                    let from = self.entity_id(source).to_owned();
                    let to = self.entity_id(target).to_owned();
                    evaluation.violations.push(Violation {
                        keys: json!({"from": from, "to": to}),
                        message: messages.remove(&(source, target)).unwrap_or_default(),
                        words: None,
                        entities: if from == to { vec![from] } else { vec![from, to] },
                        relationships: indexes.iter().map(|&index| self.relationship_id(index)).collect(),
                        indexes,
                    });
                }
            }
        }
        Ok(())
    }
}
