//! Checking that an extraction writes no value for a fact it doesn't know.

use super::read::declared_all;
use super::{FactPath, Knowledge, has_facts, owner, rules};
use crate::data_rules::{Fact, Field, FieldType};
use crate::model::{Collection, Datum, Extraction, Fields};
use crate::{Failure, fail, pointer};

/// Checks that no item writes a value for a fact its extraction, or the item
/// itself, lists as unrecorded, nor, when the extraction states its fluency,
/// for a fact above its level.
pub(crate) fn check(extraction: &Extraction, path: &str) -> Result<(), Failure> {
    if extraction.fluency.is_none() && extraction.unrecorded.is_empty() && extraction.items_unrecorded().next().is_none() {
        return Ok(());
    }
    let knowledge = Knowledge::of(extraction);
    for collection in Collection::ALL {
        for (index, item) in extraction.items(collection).iter().enumerate() {
            let item_path = pointer(&pointer(path, collection.name()), &index.to_string());
            declared_all(
                item.unrecorded,
                extraction.schema,
                &extraction.vocabularies,
                &pointer(&item_path, "unrecorded"),
            )?;
            let data_path = pointer(&item_path, "data");
            for rule in rules(extraction.schema, &extraction.vocabularies, collection, item.kind) {
                let mut check = Check {
                    knowledge: &knowledge,
                    owner: owner(rule),
                    item: item.unrecorded,
                    path: Vec::new(),
                };
                check.fields(rule.fields, item.data, &data_path)?;
            }
        }
    }
    Ok(())
}

struct Check<'c> {
    knowledge: &'c Knowledge,
    owner: &'static str,
    item: &'c [FactPath],
    path: FactPath,
}

impl Check<'_> {
    fn fields(&mut self, fields: &[Field], data: &Fields, at: &str) -> Result<(), Failure> {
        for field in fields {
            let Some(value) = data.get(field.name) else {
                continue;
            };
            let value_at = pointer(at, field.name);
            self.path.push(field.name.to_owned());
            if let Some(fact) = field.fact {
                self.fact(fact, &value_at)?;
            }
            self.value(field.field_type, value, &value_at)?;
            self.path.pop();
        }
        Ok(())
    }

    fn fact(&self, fact: Fact, at: &str) -> Result<(), Failure> {
        if self.knowledge.unrecorded.iter().chain(self.item).any(|listed| *listed == self.path) {
            return Err(fail(
                "unrecorded-value",
                at,
                "The extraction lists this fact as unrecorded, so it has no value for it",
            ));
        }
        let level = self
            .knowledge
            .fluency
            .as_ref()
            .and_then(|levels| levels.iter().find(|(name, _)| *name == self.owner))
            .map(|(_, level)| *level);
        if let Some(level) = level
            && fact.since > level
        {
            return Err(fail(
                "fact-beyond-fluency",
                at,
                &format!(
                    "{} fluency {level} doesn't include this fact, added at fluency {}",
                    self.owner, fact.since
                ),
            ));
        }
        Ok(())
    }

    fn value(&mut self, field_type: FieldType, value: &Datum, at: &str) -> Result<(), Failure> {
        if !has_facts(field_type) {
            return Ok(());
        }
        match (field_type, value) {
            (FieldType::Record(record), Datum::Object(fields)) => self.fields(record.fields, fields, at),
            (FieldType::Array(items), Datum::Array(values)) => {
                for (index, value) in values.iter().enumerate() {
                    self.value(*items, value, &pointer(at, &index.to_string()))?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
