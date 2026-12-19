//! What stages share ([`Collection`]): the facts the helper read, the registrations drawn from them and the extraction
//! they make, and the utilities that draw an item as the built-in does, so an extension's items read alike.

use crate::constants::{
    AUTHORITATIVE, DELETE, DEPENDS_ON, DERIVED, EDGE_PREFIX, ESCAPED, FACTORY_BINDING, FIRST_NUMBERED_OCCURRENCE, IMPLEMENTATION,
    IMPLEMENTATION_PREFIX, IMPLEMENTS, LAST_CONTROL, OCCURRENCE, REGISTRATION, REGISTRATION_INFIX, REGISTRATION_RELATIONSHIP, SERVICE,
    SERVICE_PREFIX, UNIDENTIFIED_KEYED_REGISTRATIONS, UTF16_UNITS,
};
use crate::facts::{Binding, Facts, Parameter, Registration};
use anyhow::{Context as _, Result};
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

/// A registration drawn into the extraction: its ID, its service's ID and the registration it was drawn from.
#[derive(Clone, Debug)]
pub struct Registered {
    pub id: String,
    pub service: String,
    pub registration: Registration,
}

/// What stages share: the facts the helper read, the definition's inputs, the registrations drawn so far (in the
/// collection's order), and the extraction's entities, relationships and metadata.
#[derive(Debug, Default)]
pub struct Collection {
    pub facts: Facts,
    /// The definition's `inputs`, so an extension's stage reads inputs of its own.
    pub inputs: Value,
    pub registered: Vec<Registered>,
    pub entities: Vec<Value>,
    pub relationships: Vec<Value>,
    pub metadata: Map<String, Value>,
    /// The IDs of the entities, so each is drawn once.
    drawn: HashSet<String>,
    /// How many registrations each service has: the next one's ordinal.
    ordinals: HashMap<String, usize>,
    /// How many of the drawn registrations register each service, which serve its dependencies while any is drawn.
    served: HashMap<String, usize>,
    /// How many times each service binds each binding.
    occurrences: HashMap<(String, String), usize>,
    /// The registrations whose key has no stable identity.
    unidentified: Vec<String>,
}

impl Collection {
    /// A collection of `facts`, for a definition with `inputs`, before any stage runs.
    pub fn new(facts: Facts, inputs: Value) -> Self {
        Collection {
            facts,
            inputs,
            ..Collection::default()
        }
    }

    /// How the type `id` reads: as .NET writes it, when the helper described it, or its full name.
    pub fn type_label(&self, id: &str) -> String {
        match self.facts.type_facts(id) {
            Some(facts) => facts.label.clone(),
            None => id.split_once(':').map_or(id, |(_, name)| name).to_owned(),
        }
    }

    /// The type `id`'s own name: as .NET writes it, when the helper described it, or the last part of its full name.
    pub fn type_name(&self, id: &str) -> String {
        match self.facts.type_facts(id) {
            Some(facts) => facts.name.clone(),
            None => {
                let label = self.type_label(id);
                label.rsplit(['.', '+']).next().unwrap_or(&label).to_owned()
            }
        }
    }

    /// Whether the entity `id` is drawn.
    pub fn has_entity(&self, id: &str) -> bool {
        self.drawn.contains(id)
    }

    /// The entity `id`, to change it.
    pub fn entity(&mut self, id: &str) -> Option<&mut Value> {
        self.entities.iter_mut().find(|entity| entity["id"] == id)
    }

    /// Draws an entity of `kind` with the confidence of what the container holds, unless one with its ID is drawn;
    /// whether it drew it.
    pub fn add_entity(&mut self, id: &str, kind: &str, label: &str, data: Value) -> bool {
        if !self.drawn.insert(id.to_owned()) {
            return false;
        }
        self.entities.push(json!({
            "id": id, "kind": kind, "label": label, "data": data, "confidence": AUTHORITATIVE, "evidence": []
        }));
        true
    }

    /// Draws a relationship of `kind` from `from` to `to` with the confidence of what the container holds; its ID is
    /// `edge:<kind>:["<from>","<to>"]`.
    pub fn link(&mut self, kind: &str, from: &str, to: &str, data: Value) {
        self.relationships.push(json!({
            "id": edge_id(kind, &[from, to]), "kind": kind, "from": from, "to": to, "data": data, "confidence": AUTHORITATIVE
        }));
    }

    /// Draws a relationship derived by the container's rules; `discriminator` tells it apart from another of `kind`
    /// between the same ends (`edge:<kind>:["<from>","<to>","<discriminator>"]`).
    pub fn derive(&mut self, kind: &str, from: &str, to: &str, discriminator: &str, data: Value) {
        self.relationships.push(json!({
            "id": edge_id(kind, &[from, to, discriminator]), "kind": kind, "from": from, "to": to, "data": data, "confidence": DERIVED
        }));
    }

    /// Removes the entity `id`, every relationship to or from it, and the registration drawn as it, if it is one: a
    /// service no drawn registration registers any more serves no dependency drawn after.
    pub fn remove(&mut self, id: &str) {
        self.drawn.remove(id);
        self.entities.retain(|entity| entity["id"] != id);
        self.relationships
            .retain(|relationship| relationship["from"] != id && relationship["to"] != id);
        let served = &mut self.served;
        self.registered.retain(|registered| {
            if registered.id != id {
                return true;
            }
            if let Some(count) = served.get_mut(&registered.service) {
                *count -= 1;
                if *count == 0 {
                    served.remove(&registered.service);
                }
            }
            false
        });
    }

    /// Draws `registration` as the built-in draws each one of the collection: its service, unless it is drawn; the
    /// registration, identified by its service and what it binds it to (and its occurrence, when the service binds
    /// that again); and the service's link to it, whose `ordinal` is its place among the service's registrations. A
    /// registration whose key has no stable identity is listed in `metadata.unidentifiedKeyedRegistrations` instead.
    /// Its ID, when it is drawn.
    pub fn register(&mut self, registration: Registration) -> Result<Option<String>> {
        let Some(key) = registration.key.as_deref() else {
            let key_type = registration.key_type.as_deref().unwrap_or_default();
            self.unidentified.push(format!("{} keyed by {key_type}", registration.service));
            self.unidentified.sort_by(|a, b| ordinal(a, b));
            self.unidentified.dedup();
            self.metadata
                .insert(UNIDENTIFIED_KEYED_REGISTRATIONS.into(), json!(self.unidentified));
            return Ok(None);
        };
        let service = service_id(&registration.service, key);
        let service_name = self.type_name(&registration.service);
        let ordinal = self.ordinals.get(&service).copied().unwrap_or_default();
        if !self.has_entity(&service) {
            let label = self.type_label(&registration.service);
            let data = json!({"type": registration.service, "key": registration.key_shown()});
            self.add_entity(&service, SERVICE, &label, data);
        }
        self.ordinals.insert(service.clone(), ordinal + 1);
        let binding = registration
            .binding()
            .with_context(|| format!("Unsupported service descriptor for {}", registration.service))?;
        let (binds, shown) = match binding {
            Binding::Type(implementation) | Binding::Instance(implementation) => {
                (implementation.to_owned(), self.type_name(implementation))
            }
            Binding::Factory(factory) => (format!("{FACTORY_BINDING}{}", factory.binds), factory.shown.clone()),
        };
        let seen = self.occurrences.entry((service.clone(), binds.clone())).or_default();
        *seen += 1;
        let suffix = occurrence(*seen);
        let id = format!("{service}{REGISTRATION_INFIX}{binds}{suffix}");
        let mut data = json!({"lifetime": registration.lifetime, "keyed": registration.keyed, "registrationKind": registration.kind});
        let label = match binding {
            Binding::Factory(_) => {
                // A factory reads as its source names it, and the same one registered again by its occurrence, so a
                // service's factory registrations read apart.
                let shown = if suffix.is_empty() { shown } else { format!("{shown} {suffix}") };
                data["factory"] = json!(shown);
                format!("{service_name}: {shown}")
            }
            _ => {
                data["implementation"] = json!(binds);
                format!("{service_name}: {shown}{suffix}")
            }
        };
        self.add_entity(&id, REGISTRATION, &label, data);
        self.link(REGISTRATION_RELATIONSHIP, &service, &id, json!({"ordinal": ordinal}));
        *self.served.entry(service.clone()).or_default() += 1;
        self.registered.push(Registered {
            id: id.clone(),
            service,
            registration,
        });
        Ok(Some(id))
    }

    /// Draws the implementation type `implementation` (once) and the registration `registration`'s link to it.
    pub fn implementation(&mut self, registration: &str, implementation: &str) {
        let id = implementation_id(implementation);
        let label = self.type_label(implementation);
        self.add_entity(&id, IMPLEMENTATION, &label, json!({"type": implementation}));
        self.link(IMPLEMENTS, registration, &id, json!({}));
    }

    /// Whether the service `id` is drawn and a drawn registration registers it, so it serves the dependencies that ask
    /// for it. A service a stage removed serves none.
    pub fn serves(&self, id: &str) -> bool {
        self.served.contains_key(id) && self.has_entity(id)
    }

    /// The service the container resolves for `parameter` among those drawn, and whether it resolves all its
    /// registrations (an `IEnumerable<T>`): its own type's, or, for a closed generic type, its generic type
    /// definition's. `None` when no drawn service serves it, or its key has no stable identity.
    pub fn dependency(&self, parameter: &Parameter) -> Option<(String, bool)> {
        let key = parameter.key.as_deref()?;
        std::iter::once(&parameter.r#type)
            .chain(&parameter.definition)
            .map(|candidate| service_id(candidate, key))
            .find(|service| self.serves(service))
            .map(|service| (service, parameter.collection))
    }

    /// The constructor the container calls to construct the type `implementation`, by its own rule: the greediest
    /// public constructor whose every parameter is either served by a drawn service or has a default. `None` when
    /// none can be called, or the helper didn't read the type's constructors (it reads those of each closed type a
    /// type registration binds).
    pub fn constructor(&self, implementation: &str) -> Option<&[Parameter]> {
        let mut constructors: Vec<&Vec<Parameter>> = self.facts.type_facts(implementation)?.constructors.as_ref()?.iter().collect();
        constructors.sort_by_key(|parameters| std::cmp::Reverse(parameters.len()));
        constructors
            .into_iter()
            .find(|parameters| {
                parameters
                    .iter()
                    .all(|parameter| parameter.optional || self.dependency(parameter).is_some())
            })
            .map(Vec::as_slice)
    }

    /// Draws each dependency of the implementation `id` (an `implementation:` entity) that `parameters` ask for: a
    /// derived `dependsOn` relationship to the service the container resolves for each, identified by the parameter's
    /// name, never its position.
    pub fn depend(&mut self, id: &str, parameters: &[Parameter]) {
        for parameter in parameters {
            let Some((target, collection)) = self.dependency(parameter) else {
                continue;
            };
            // A dependency is its parameter's name, never its position, and its position is no part of it either:
            // inserting or reordering parameters adds, removes or changes no other dependency.
            let discriminator = parameter.name.clone().unwrap_or_else(|| parameter.position.to_string());
            let data = json!({"parameter": parameter.name, "collection": collection, "optional": parameter.optional});
            self.derive(DEPENDS_ON, id, &target, &discriminator, data);
        }
    }

    /// The closed implementation types the container constructs for the drawn type registrations, by their
    /// `implementation:` IDs, in ID order.
    pub fn constructed(&self) -> BTreeMap<OrdinalKey, String> {
        let mut constructed = BTreeMap::new();
        for registered in &self.registered {
            if let Some(Binding::Type(implementation)) = registered.registration.binding()
                && self.facts.type_facts(implementation).is_some_and(|facts| !facts.open_generic)
            {
                constructed
                    .entry(OrdinalKey(implementation_id(implementation)))
                    .or_insert_with(|| implementation.to_owned());
            }
        }
        constructed
    }

    /// The extraction: its entities and relationships in ID order, and its metadata.
    pub fn into_extraction(mut self) -> Value {
        self.entities.sort_by(|a, b| ordinal(id_of(a), id_of(b)));
        self.relationships.sort_by(|a, b| ordinal(id_of(a), id_of(b)));
        projections_extractor_sdk::extraction(crate::SCHEMA, self.entities, self.relationships, Some(Value::Object(self.metadata)))
    }
}

fn id_of(item: &Value) -> &str {
    item["id"].as_str().unwrap_or_default()
}

/// The occurrence suffix of the `seen`th registration of one binding for one service: none for the first, then `#2`,
/// `#3`, ….
fn occurrence(seen: usize) -> String {
    if seen < FIRST_NUMBERED_OCCURRENCE {
        String::new()
    } else {
        format!("{OCCURRENCE}{seen}")
    }
}

/// The ID of the service of type `type_id` registered with the key whose identity is `key` (`unkeyed` for none):
/// `service:<type>:<key>`.
pub fn service_id(type_id: &str, key: &str) -> String {
    format!("{SERVICE_PREFIX}{type_id}:{key}")
}

/// The ID of the implementation type `type_id`: `implementation:<type>`.
pub fn implementation_id(type_id: &str) -> String {
    format!("{IMPLEMENTATION_PREFIX}{type_id}")
}

/// The ID of a relationship of `kind` between `ends` (its `from` and `to`, and what tells it apart from another
/// between them): `edge:<kind>:` and the ends as a JSON array, written as .NET writes one, so an ID reads alike
/// whichever side drew it.
pub fn edge_id(kind: &str, ends: &[&str]) -> String {
    let mut id = format!("{EDGE_PREFIX}{kind}:[");
    for (index, end) in ends.iter().enumerate() {
        if index > 0 {
            id.push(',');
        }
        id.push('"');
        for character in end.chars() {
            escape(&mut id, character);
        }
        id.push('"');
    }
    id.push(']');
    id
}

/// Writes `character` as System.Text.Json's default encoder does in a string: a backslash and the short control
/// escapes as JSON writes them, and every other control character, HTML-sensitive or non-ASCII one as `\uXXXX` UTF-16
/// code units, in upper case.
fn escape(out: &mut String, character: char) {
    match character {
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        _ if character <= LAST_CONTROL || character == DELETE || !character.is_ascii() || ESCAPED.contains(&character) => {
            let mut units = [0u16; UTF16_UNITS];
            for unit in character.encode_utf16(&mut units) {
                let _ = write!(out, "\\u{unit:04X}");
            }
        }
        _ => out.push(character),
    }
}

/// Compares IDs as .NET's ordinal comparison does: by their UTF-16 code units.
pub fn ordinal(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// An ID ordered as .NET's ordinal comparison orders it ([`ordinal`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdinalKey(pub String);

impl Ord for OrdinalKey {
    fn cmp(&self, other: &Self) -> Ordering {
        ordinal(&self.0, &other.0)
    }
}

impl PartialOrd for OrdinalKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
