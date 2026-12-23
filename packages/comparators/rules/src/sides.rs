//! Each revision's items as rules read them, built from the Engine's typed
//! extraction only as far as the rules can read them.
//!
//! A change's items (`item`, `befores`, `afters`) are converted when the
//! change is evaluated. The inputs that hold whole revisions, `before`,
//! `after` and `lookup`, are built with only the fields the rules read
//! ([`Reads`]): a file that reads `lookup.before.entities[id]` and
//! `before.schema` gets those, not every relationship three times over. They
//! are built item by item, straight into the values expressions see, so no
//! revision is ever held as a whole in another form.

use crate::rules::Reads;
use crate::value::{item_to_cel, to_cel};
use cel::Value as Cel;
use cel::common::types::{CelList, CelMap, CelMapKey};
use cel::common::value::Val;
use projections_engine::{Collection, Extraction, ItemRef};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// Both revisions' items, before then after.
pub type Sides<'a> = [Side<'a>; 2];

/// The names of the inputs that hold the revisions, and of `lookup`'s sides.
pub const NAMES: [&str; 2] = ["before", "after"];

/// One revision's items.
pub struct Side<'a> {
    extraction: &'a Extraction,
    /// Each collection's item positions by ID: entities, then relationships.
    positions: [HashMap<&'a str, usize>; 2],
}

fn at(collection: Collection) -> usize {
    usize::from(collection == Collection::Relationships)
}

impl<'a> Side<'a> {
    pub fn new(extraction: &'a Extraction) -> Self {
        let positions = Collection::ALL.map(|collection| {
            items(extraction, collection)
                .enumerate()
                .map(|(position, item)| (item.id, position))
                .collect()
        });
        Side { extraction, positions }
    }

    /// Whether it has an item of `collection` with `id`.
    pub fn has(&self, collection: Collection, id: &str) -> bool {
        self.positions[at(collection)].contains_key(id)
    }

    /// The item of `collection` with `id`, converted for rules.
    pub fn item(&self, collection: Collection, id: &str) -> Option<Cel> {
        let position = *self.positions[at(collection)].get(id)?;
        let item = match collection {
            Collection::Entities => self.extraction.entities()[position].view(),
            Collection::Relationships => self.extraction.relationships()[position].view(),
        };
        Some(item_to_cel(&item.to_json()))
    }

    /// `before` or `after`: the extraction's fields that `reads` reads.
    pub fn extraction(&self, reads: &Reads) -> Box<dyn Val> {
        let mut fields: Vec<(String, Box<dyn Val>)> = Vec::new();
        for collection in Collection::ALL {
            if reads.field(collection.name()).any() {
                let listed: Vec<Box<dyn Val>> = items(self.extraction, collection).map(item_val).collect();
                fields.push((collection.name().to_owned(), Box::new(CelList::from(listed))));
            }
        }
        let others = match reads {
            Reads::All => true,
            Reads::None => false,
            Reads::Fields(read) => read.keys().any(|name| !is_collection(name)),
        };
        if let (true, Value::Object(written)) = (others, self.extraction.fields_to_json()) {
            for (name, value) in written {
                if reads.field(&name).any() {
                    fields.push((name, val(to_cel(&value))));
                }
            }
        }
        map(fields)
    }

    /// One side of `lookup`, with the parts `reads` reads: entities and
    /// relationships by ID, and relationships by the entity they point to
    /// (`incoming`) and from (`outgoing`).
    fn lookup(&self, reads: &Reads) -> Box<dyn Val> {
        let mut fields: Vec<(String, Box<dyn Val>)> = Vec::new();
        for collection in Collection::ALL {
            if reads.field(collection.name()).any() {
                let by_id = items(self.extraction, collection).map(|item| (item.id.to_owned(), item_val(item)));
                fields.push((collection.name().to_owned(), map(by_id)));
            }
        }
        for (name, incoming) in [("incoming", true), ("outgoing", false)] {
            if !reads.field(name).any() {
                continue;
            }
            let mut by_endpoint: BTreeMap<&str, Vec<Box<dyn Val>>> = BTreeMap::new();
            for relationship in self.extraction.relationships() {
                let endpoint = if incoming {
                    &relationship.shape.to
                } else {
                    &relationship.shape.from
                };
                by_endpoint.entry(endpoint).or_default().push(item_val(relationship.view()));
            }
            let lists = by_endpoint.into_iter().map(|(id, listed)| {
                let listed: Box<dyn Val> = Box::new(CelList::from(listed));
                (id.to_owned(), listed)
            });
            fields.push((name.to_owned(), map(lists)));
        }
        map(fields)
    }
}

/// `lookup`, with the parts `reads` reads of each side.
pub fn lookup(sides: &Sides, reads: &Reads) -> Box<dyn Val> {
    map(NAMES
        .into_iter()
        .zip(sides)
        .filter(|(name, _)| reads.field(name).any())
        .map(|(name, side)| (name.to_owned(), side.lookup(&reads.field(name)))))
}

fn is_collection(name: &str) -> bool {
    Collection::ALL.iter().any(|collection| collection.name() == name)
}

fn items(extraction: &Extraction, collection: Collection) -> Box<dyn Iterator<Item = ItemRef<'_>> + '_> {
    match collection {
        Collection::Entities => Box::new(extraction.entities().iter().map(|entity| entity.view())),
        Collection::Relationships => Box::new(extraction.relationships().iter().map(|relationship| relationship.view())),
    }
}

/// A value as expressions see it.
fn val(value: Cel) -> Box<dyn Val> {
    value.try_into().expect("JSON values convert")
}

/// An item as expressions see it.
fn item_val(item: ItemRef) -> Box<dyn Val> {
    val(item_to_cel(&item.to_json()))
}

fn map(fields: impl IntoIterator<Item = (String, Box<dyn Val>)>) -> Box<dyn Val> {
    let fields: HashMap<CelMapKey, Box<dyn Val>> = fields.into_iter().map(|(key, value)| (CelMapKey::from(key), value)).collect();
    Box::new(CelMap::from(fields))
}
