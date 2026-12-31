//! `values` and `same-value`: a list field's values, and agreement on one value.

use super::words::{VALUE_FORBIDDEN, VALUE_OUTSIDE, VALUES_DIFFER, value_text};
use super::{Evaluation, Subject, Violation, code};
use crate::structural::model::*;
use crate::structural::read::sorted;
use projections_engine::messages::Message;
use serde_json::{Value, json};

impl Subject<'_> {
    pub(super) fn values(
        &self,
        rule: &Rule,
        select: &Ref<EntitySelector>,
        field: &FieldPath,
        mode: &ValuesMode,
        evaluation: &mut Evaluation,
    ) -> Result<(), String> {
        let matched = self.entity_ref(select)?;
        for (index, entity) in self.entities.iter().enumerate().filter(|(index, _)| matched[*index]) {
            evaluation.selected += 1;
            let values = match field.get(entity) {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(values)) => values.clone(),
                Some(_) => {
                    return Err(format!("`{}` of {} is not a list", field.text, code(self.entity_name(index))));
                }
            };
            let mut reported = false;
            for value in sorted(values) {
                if !matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
                    return Err(format!(
                        "`{}` of {} holds {value}, not a string, number or Boolean",
                        field.text,
                        code(self.entity_name(index))
                    ));
                }
                let offending = match mode {
                    ValuesMode::NoneOf(listed) => listed.contains(&value),
                    ValuesMode::SubsetOf(listed) => !listed.contains(&value),
                };
                if !offending {
                    continue;
                }
                reported = true;
                let id = self.entity_id(index).to_owned();
                let keys = json!({"entity": id, "field": field.text, "value": value});
                let (words_id, listed) = match mode {
                    ValuesMode::NoneOf(listed) => (VALUE_FORBIDDEN, listed),
                    ValuesMode::SubsetOf(listed) => (VALUE_OUTSIDE, listed),
                };
                let message = Message::new(words_id)
                    .arg("entity", self.entity_name(index))
                    .arg("value", value_text(&value))
                    .arg("field", field.text.as_str())
                    .arg("listed", listed.iter().map(value_text).collect::<Vec<_>>())
                    .arg("rule", rule.id.as_str());
                let (message, words) = self.custom_message(rule, &keys, &[("item", &self.entity_values[index])], message)?;
                evaluation.violations.push(Violation {
                    keys,
                    message,
                    words,
                    entities: vec![id],
                    relationships: Vec::new(),
                    indexes: Vec::new(),
                });
            }
            if !reported {
                evaluation.conforming += 1;
            }
        }
        Ok(())
    }

    pub(super) fn same_value(
        &self,
        rule: &Rule,
        select: &Ref<EntitySelector>,
        field: &FieldPath,
        evaluation: &mut Evaluation,
    ) -> Result<(), String> {
        let matched = self.entity_ref(select)?;
        let mut values = Vec::new();
        let mut entities = Vec::new();
        for (index, entity) in self.entities.iter().enumerate().filter(|(index, _)| matched[*index]) {
            values.push(field.get(entity).cloned().unwrap_or(Value::Null));
            entities.push(self.entity_id(index).to_owned());
        }
        evaluation.selected = entities.len();
        let distinct = sorted(values);
        if distinct.len() > 1 {
            let keys = json!({"field": field.text, "value": distinct});
            let message = Message::new(VALUES_DIFFER)
                .arg("count", distinct.len())
                .arg("field", field.text.as_str())
                .arg("values", distinct.iter().map(value_text).collect::<Vec<_>>())
                .arg("rule", rule.id.as_str());
            let (message, words) = self.custom_message(rule, &keys, &[], message)?;
            evaluation.violations.push(Violation {
                keys,
                message,
                words,
                entities,
                relationships: Vec::new(),
                indexes: Vec::new(),
            });
        } else {
            evaluation.conforming = evaluation.selected;
        }
        Ok(())
    }
}
