//! Reading an extraction's `fluency` and its `unrecorded` lists.

use super::{FactPath, MAX_FACT_PATH, MAX_UNRECORDED, level, owner};
use crate::canonical::{canonical_order, word};
use crate::data_rules::{DATA_RULES, Fact, Field, FieldType};
use crate::parse::fields::{array, object, text};
use crate::{Failure, fail, pointer, utf16_cmp};
use serde_json::Value;
use std::cmp::Ordering;

/// An extraction's `fluency`: a level for the schema and each vocabulary it
/// follows, each at most the level this Engine knows, in canonical order.
pub(crate) fn fluency(
    value: &Value,
    schema: &'static str,
    vocabularies: &[&'static str],
    path: &str,
) -> Result<Vec<(&'static str, u32)>, Failure> {
    let mut levels = Vec::new();
    for (name, stated) in object(value, path)? {
        let at = pointer(path, name);
        let Some(owner_name) = std::iter::once(&schema).chain(vocabularies).find(|known| **known == name.as_str()) else {
            return Err(fail(
                "invalid-fluency",
                &at,
                "Fluency names only the schema and the vocabularies the extraction follows",
            ));
        };
        let Some(stated) = stated.as_u64().filter(|stated| *stated >= 1) else {
            return Err(fail("invalid-fluency", &at, "Expected a fluency level: a positive integer"));
        };
        let known = level(owner_name);
        if stated > u64::from(known) {
            let knows = if known == 0 {
                "no fluency levels of it".to_owned()
            } else {
                format!("fluency {known}")
            };
            return Err(fail(
                "newer-fluency",
                &at,
                &format!("{owner_name} fluency {stated}; this CLI knows {knows}: update Projections"),
            ));
        }
        levels.push((*owner_name, stated as u32));
    }
    for owner_name in std::iter::once(&schema).chain(vocabularies) {
        if level(owner_name) > 0 && !levels.iter().any(|(name, _)| name == owner_name) {
            return Err(fail(
                "missing-fluency",
                path,
                &format!("An extraction that states its fluency states it for {owner_name}, which it follows"),
            ));
        }
    }
    canonical_order(&mut levels, |(name, _)| vec![word(name)]);
    Ok(levels)
}

/// An `unrecorded` list: distinct paths of facts the schema or the
/// vocabularies declare, in canonical order.
pub(crate) fn unrecorded(value: &Value, schema: &str, vocabularies: &[&'static str], path: &str) -> Result<Vec<FactPath>, Failure> {
    let paths = paths(value, path)?;
    declared_all(&paths, schema, vocabularies, path)?;
    Ok(paths)
}

/// Fails unless each of `paths` names a fact the schema or the vocabularies
/// declare; `path` is the list's.
pub(super) fn declared_all(paths: &[FactPath], schema: &str, vocabularies: &[&'static str], path: &str) -> Result<(), Failure> {
    match paths
        .iter()
        .position(|fact_path| declared(fact_path, schema, vocabularies).is_none())
    {
        Some(index) => Err(fail(
            "unknown-fact",
            &pointer(path, &index.to_string()),
            &format!("Names no fact of {schema} or the vocabularies the extraction follows"),
        )),
        None => Ok(()),
    }
}

/// A list of fact paths, read as written: 1 to `MAX_UNRECORDED` distinct
/// paths, in canonical order.
pub(crate) fn paths(value: &Value, path: &str) -> Result<Vec<FactPath>, Failure> {
    let items = array(value, path)?;
    if items.is_empty() || items.len() > MAX_UNRECORDED {
        return Err(fail(
            "invalid-unrecorded",
            path,
            &format!("Expected 1 to {MAX_UNRECORDED} facts; omit unrecorded otherwise"),
        ));
    }
    let mut paths: Vec<FactPath> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        paths.push(fact_path(item, &pointer(path, &index.to_string()))?);
    }
    paths.sort_by(|a, b| path_cmp(a, b));
    if paths.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(fail("duplicate-unrecorded", path, "Each fact is listed once"));
    }
    Ok(paths)
}

fn fact_path(value: &Value, path: &str) -> Result<FactPath, Failure> {
    let segments = array(value, path)?;
    if segments.is_empty() || segments.len() > MAX_FACT_PATH {
        return Err(fail(
            "invalid-fact-path",
            path,
            &format!("Expected a fact's path: 1 to {MAX_FACT_PATH} keys"),
        ));
    }
    segments
        .iter()
        .enumerate()
        .map(|(index, segment)| Ok(text(segment, &pointer(path, &index.to_string()), true)?.to_owned()))
        .collect()
}

/// Orders fact paths key by key, by UTF-16 code units.
fn path_cmp(a: &[String], b: &[String]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(x, y)| utf16_cmp(x, y))
        .find(|order| *order != Ordering::Equal)
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// The fact a path names in the rules of `schema` and `vocabularies`, with
/// its owner; `None` when it names none. Lists of values are passed through.
fn declared(path: &[String], schema: &str, vocabularies: &[&'static str]) -> Option<(&'static str, Fact)> {
    DATA_RULES
        .iter()
        .filter(|rule| rule.schema == schema && rule.vocabulary.is_none_or(|vocabulary| vocabularies.contains(&vocabulary)))
        .find_map(|rule| fact_in(rule.fields, path).map(|fact| (owner(rule), fact)))
}

fn fact_in(fields: &[Field], path: &[String]) -> Option<Fact> {
    let (name, rest) = path.split_first()?;
    let field = fields.iter().find(|field| field.name == name)?;
    if rest.is_empty() {
        return field.fact;
    }
    let mut field_type = field.field_type;
    while let FieldType::Array(items) = field_type {
        field_type = *items;
    }
    match field_type {
        FieldType::Record(record) => fact_in(record.fields, rest),
        _ => None,
    }
}
