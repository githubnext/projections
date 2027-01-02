//! Facts and fluency (docs/contracts/fluency.md): which facts each
//! side of a comparison knows, and the one rule that compares them.
//!
//! A fact is a `data` field its schema or vocabulary declares with `since`,
//! the fluency level that added it, and, when its absence means a value, that
//! value (its default). An extraction's `fluency` says the level it writes
//! for each schema and vocabulary it follows, and `unrecorded` (the run's and
//! each item's) the facts of those levels it didn't record. An extraction
//! without `fluency` reads as level 1, where a later fact is known only for
//! an item that writes it.
//!
//! A matched pair's facts compare by what both sides know: a fact known to
//! both compares with absence read as its default; one known to one side only
//! is no change at its default, and otherwise is reported as `unrecorded`; a
//! fact known to neither is ignored, and a fact without a default compares
//! only when both sides have a value.

mod check;

pub(crate) use check::check;

use crate::data_rules::{DATA_RULES, DataRule, Fact, Field, FieldType};
use crate::model::{Collection, Datum, Extraction, Fields, ItemRef, Side};
use crate::{Failure, fail, pointer, utf16_cmp};
use projections_engine_verified::content::Skip;
use std::cmp::Ordering;

/// At most this many facts are listed as `unrecorded`, by the run or one item.
pub const MAX_UNRECORDED: usize = 256;
/// At most this many segments make a fact's path.
pub const MAX_FACT_PATH: usize = 32;

/// A fact's path: its keys under `data`. Lists of values are passed through,
/// so a path names the fact in every member.
pub type FactPath = Vec<String>;

/// One segment of where a fact is in one item: a key, or a position in a
/// list of values.
#[derive(Debug, Clone, PartialEq)]
pub enum PathStep {
    Key(String),
    Index(usize),
}

/// A fact only one side of a matched pair knows, holding a value other than
/// its default there.
#[derive(Debug, Clone, PartialEq)]
pub struct Unrecorded {
    /// Where it is in the item, under `data`.
    pub path: Vec<PathStep>,
    /// The side that knows it.
    pub side: Side,
    /// Its value there.
    pub value: Datum,
}

/// The schema or vocabulary that owns a rule's facts.
fn owner(rule: &DataRule) -> &'static str {
    rule.vocabulary.unwrap_or(rule.schema)
}

/// The highest `since` among `fields` and the fields of their records.
fn highest(fields: &[Field]) -> u32 {
    fields
        .iter()
        .map(|field| field.fact.map_or(0, |fact| fact.since).max(highest_in(field.field_type)))
        .max()
        .unwrap_or(0)
}

fn highest_in(field_type: FieldType) -> u32 {
    match field_type {
        FieldType::Record(record) => highest(record.fields),
        FieldType::Array(items) => highest_in(*items),
        _ => 0,
    }
}

/// A schema's or vocabulary's current fluency level: the highest `since`
/// among its facts, 0 when it has none.
pub fn level(owner_name: &str) -> u32 {
    DATA_RULES
        .iter()
        .filter(|rule| owner(rule) == owner_name)
        .map(|rule| highest(rule.fields))
        .max()
        .unwrap_or(0)
}

/// Whether a value of this type holds facts of its own.
fn has_facts(field_type: FieldType) -> bool {
    match field_type {
        FieldType::Record(record) => record
            .fields
            .iter()
            .any(|field| field.fact.is_some() || has_facts(field.field_type)),
        FieldType::Array(items) => has_facts(*items),
        _ => false,
    }
}

/// The rules of `schema` and `vocabularies` that apply to an item of
/// `collection` and `kind`.
fn rules<'r>(
    schema: &'r str,
    vocabularies: &'r [&'static str],
    collection: Collection,
    kind: &'r str,
) -> impl Iterator<Item = &'static DataRule> + 'r {
    DATA_RULES.iter().filter(move |rule| {
        rule.schema == schema
            && rule.vocabulary.is_none_or(|vocabulary| vocabularies.contains(&vocabulary))
            && rule.collection == collection.name()
            && rule.kinds.is_none_or(|kinds| kinds.contains(&kind))
    })
}

/// What one extraction says it knows: its fluency, `None` when it doesn't
/// state it, and the facts its run didn't record.
#[derive(Debug, Clone, Default)]
pub struct Knowledge {
    fluency: Option<Vec<(&'static str, u32)>>,
    unrecorded: Vec<FactPath>,
}

impl Knowledge {
    pub fn of(extraction: &Extraction) -> Knowledge {
        Knowledge {
            fluency: extraction.fluency.clone(),
            unrecorded: extraction.unrecorded.clone(),
        }
    }

    /// Whether the side knows the fact at `path`, of `owner` at level
    /// `since`, for an item that lists `item` as unrecorded and does or
    /// doesn't write a value for it. A schema or vocabulary the extraction
    /// doesn't state a level for reads as level 1, where a later fact is
    /// known only where the item writes it.
    fn knows(&self, owner_name: &str, since: u32, path: &[String], item: &[FactPath], present: bool) -> bool {
        if self.unrecorded.iter().chain(item).any(|listed| listed == path) {
            return false;
        }
        let stated = self
            .fluency
            .as_ref()
            .and_then(|levels| levels.iter().find(|(name, _)| *name == owner_name))
            .map(|(_, level)| *level);
        match stated {
            Some(level) => since <= level,
            None => since <= 1 || present,
        }
    }
}

/// Both sides' knowledge, for comparing their matched pairs.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The rules with facts of the schema and the vocabularies either side
    /// declares.
    rules: Vec<&'static DataRule>,
    sides: [Knowledge; 2],
}

/// A matched pair's data with its facts normalized for comparison: each fact
/// known to both left out where it holds its default, each fact known to one
/// side only or to neither left out, and facts without a default kept only
/// where both sides have a value. `unrecorded` lists the facts only one side
/// knows that hold a value other than their default there.
#[derive(Debug, Clone)]
pub struct Normalized {
    pub before: Fields,
    pub after: Fields,
    pub unrecorded: Vec<Unrecorded>,
}

/// Where the walk is: the fact's path, its place in the item and each side's
/// item-level `unrecorded`.
struct Walk<'w> {
    facts: &'w Facts,
    protect: &'w Skip,
    owner: &'static str,
    items: [&'w [FactPath]; 2],
    path: FactPath,
    steps: Vec<PathStep>,
    unrecorded: Vec<Unrecorded>,
}

impl Normalized {
    /// The pair's items with their normalized data.
    pub fn items<'a>(&'a self, before: &ItemRef<'a>, after: &ItemRef<'a>) -> (ItemRef<'a>, ItemRef<'a>) {
        (
            ItemRef {
                data: &self.before,
                ..*before
            },
            ItemRef {
                data: &self.after,
                ..*after
            },
        )
    }
}

impl Facts {
    /// The knowledge of two extractions, or none when their schemas differ or
    /// declare no facts.
    pub fn of(before: &Extraction, after: &Extraction) -> Option<Facts> {
        if before.schema != after.schema {
            return None;
        }
        let declared = |vocabulary: &'static str| before.vocabularies.contains(&vocabulary) || after.vocabularies.contains(&vocabulary);
        let rules: Vec<&'static DataRule> = DATA_RULES
            .iter()
            .filter(|rule| rule.schema == after.schema && rule.vocabulary.is_none_or(declared))
            .filter(|rule| highest(rule.fields) != 0)
            .collect();
        (!rules.is_empty()).then(|| Facts {
            rules,
            sides: [Knowledge::of(before), Knowledge::of(after)],
        })
    }

    /// A matched pair's data normalized for comparison, or `None` when no
    /// fact applies or the data are equal, so nothing needs normalizing. A
    /// fact at, above or below a path `protect` sets aside (a volatile value,
    /// a presentation field) keeps its values as written, and is never
    /// reported.
    pub fn normalize(&self, before: &ItemRef, after: &ItemRef, protect: &Skip) -> Option<Normalized> {
        if before.data == after.data {
            return None;
        }
        let collection = before.collection.name();
        let applicable: Vec<&DataRule> = self
            .rules
            .iter()
            .copied()
            .filter(|rule| rule.collection == collection)
            .filter(|rule| rule.kinds.is_none_or(|kinds| kinds.contains(&after.kind)))
            .collect();
        if applicable.is_empty() {
            return None;
        }
        let mut normalized = Normalized {
            before: before.data.clone(),
            after: after.data.clone(),
            unrecorded: Vec::new(),
        };
        for rule in applicable {
            let mut walk = Walk {
                facts: self,
                protect,
                owner: owner(rule),
                items: [before.unrecorded, after.unrecorded],
                path: Vec::new(),
                steps: Vec::new(),
                unrecorded: Vec::new(),
            };
            walk.fields(rule.fields, &mut normalized.before, &mut normalized.after);
            normalized.unrecorded.append(&mut walk.unrecorded);
        }
        normalized.unrecorded.sort_by(|a, b| steps_cmp(&a.path, &b.path));
        Some(normalized)
    }
}

impl Walk<'_> {
    fn fields(&mut self, fields: &[Field], before: &mut Fields, after: &mut Fields) {
        for field in fields {
            self.path.push(field.name.to_owned());
            self.steps.push(PathStep::Key(field.name.to_owned()));
            match field.fact {
                Some(fact) => self.fact(field, fact, before, after),
                None => {
                    if has_facts(field.field_type)
                        && let (Some(old), Some(new)) = (before.get_mut(field.name), after.get_mut(field.name))
                    {
                        self.nested(field.field_type, old, new);
                    }
                }
            }
            self.path.pop();
            self.steps.pop();
        }
    }

    /// One fact of the pair, by what each side knows.
    fn fact(&mut self, field: &Field, fact: Fact, before: &mut Fields, after: &mut Fields) {
        let name = field.name;
        match protection(self.protect, &self.steps) {
            Protection::None => {}
            Protection::Within => return,
            // A protected path below: the container stays as written, and each fact inside checks its own.
            Protection::Above => {
                if let (Some(old), Some(new)) = (before.get_mut(name), after.get_mut(name)) {
                    self.nested(field.field_type, old, new);
                }
                return;
            }
        }
        let known = [(0, &*before), (1, &*after)].map(|(side, data)| {
            self.facts.sides[side].knows(self.owner, fact.since, &self.path, self.items[side], data.contains_key(name))
        });
        match (fact.default, known) {
            (Some(default), [true, true]) => {
                let mut old = before.remove(name).unwrap_or_else(|| default.to_datum());
                let mut new = after.remove(name).unwrap_or_else(|| default.to_datum());
                self.nested(field.field_type, &mut old, &mut new);
                if !default.is(&old) {
                    before.insert(name.to_owned(), old);
                }
                if !default.is(&new) {
                    after.insert(name.to_owned(), new);
                }
            }
            (Some(default), [true, false] | [false, true]) => {
                let (side, value) = if known[0] {
                    (Side::Before, before.remove(name))
                } else {
                    (Side::After, after.remove(name))
                };
                before.remove(name);
                after.remove(name);
                if let Some(value) = value.filter(|value| !default.is(value)) {
                    self.unrecorded.push(Unrecorded {
                        path: self.steps.clone(),
                        side,
                        value,
                    });
                }
            }
            (None, [true, true]) if before.contains_key(name) && after.contains_key(name) => {
                if let (Some(old), Some(new)) = (before.get_mut(name), after.get_mut(name)) {
                    self.nested(field.field_type, old, new);
                }
            }
            _ => {
                before.remove(name);
                after.remove(name);
            }
        }
    }

    /// The facts inside a value both sides hold: a record's, and in a list of
    /// values each member's, by position.
    fn nested(&mut self, field_type: FieldType, before: &mut Datum, after: &mut Datum) {
        if !has_facts(field_type) {
            return;
        }
        match (field_type, before, after) {
            (FieldType::Record(record), Datum::Object(old), Datum::Object(new)) => self.fields(record.fields, old, new),
            (FieldType::Array(items), Datum::Array(olds), Datum::Array(news)) => {
                for (index, (old, new)) in olds.iter_mut().zip(news.iter_mut()).enumerate() {
                    self.steps.push(PathStep::Index(index));
                    self.nested(*items, old, new);
                    self.steps.pop();
                }
            }
            _ => {}
        }
    }
}

/// Where a path in an item is beside the paths a comparison sets aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Protection {
    /// Neither at, above nor below one.
    None,
    /// At or below one: its values stay as written.
    Within,
    /// Above one: it holds one.
    Above,
}

/// Where `path` is beside the paths `skip` sets aside.
fn protection(skip: &Skip, path: &[PathStep]) -> Protection {
    let mut node = skip;
    for step in path {
        if node.here {
            return Protection::Within;
        }
        let below = match step {
            PathStep::Key(key) => node.below.get(key),
            PathStep::Index(index) => node.below.get(&index.to_string()),
        };
        match below {
            Some(below) => node = below,
            None => return Protection::None,
        }
    }
    if node.here { Protection::Within } else { Protection::Above }
}

/// Orders concrete paths segment by segment: keys by UTF-16 code units,
/// positions by number, and a key before a position.
pub fn steps_cmp(a: &[PathStep], b: &[PathStep]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        let order = match (x, y) {
            (PathStep::Key(x), PathStep::Key(y)) => utf16_cmp(x, y),
            (PathStep::Index(x), PathStep::Index(y)) => x.cmp(y),
            (PathStep::Key(_), PathStep::Index(_)) => Ordering::Less,
            (PathStep::Index(_), PathStep::Key(_)) => Ordering::Greater,
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Fails unless each of `paths` names a fact the schema or the vocabularies
/// declare; `path` is the list's.
pub(crate) fn declared_all(paths: &[FactPath], schema: &str, vocabularies: &[&'static str], path: &str) -> Result<(), Failure> {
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

#[cfg(test)]
mod tests;
