//! A schema read from any number of documents: each named type with its extensions folded in, each directive
//! definition, and the root operation types, as GraphQL builds one schema from all of them.

use crate::syntax::{Definition, DirectiveDefinition, Document, Location, SchemaDefinition, TypeDefinition};
use std::collections::BTreeMap;

/// The operations a schema can have a root type for, in the order SDL lists them.
pub const OPERATIONS: [&str; 3] = ["query", "mutation", "subscription"];

/// The names a root operation type has when no schema definition names it: `Query` for `query`.
pub const DEFAULT_ROOTS: [(&str, &str); 3] = [("query", "Query"), ("mutation", "Mutation"), ("subscription", "Subscription")];

/// The schema the documents define together.
#[derive(Clone, Debug, Default)]
pub struct Schema {
    /// Each named type, by name, its extensions folded into it in the order the documents give them. A type that is
    /// only extended (a federated subgraph's `extend type Query`) is read from its extensions.
    pub types: BTreeMap<String, TypeDefinition>,
    /// Each directive definition, by name.
    pub directives: BTreeMap<String, DirectiveDefinition>,
    /// The schema definition, its extensions folded in, when the documents write one.
    pub definition: Option<SchemaDefinition>,
    /// What reading the documents left out, such as a type defined twice.
    pub notes: Vec<String>,
}

fn place(at: &Location) -> String {
    format!("{}:{}", at.file, at.line)
}

impl Schema {
    /// The schema `documents` define together.
    pub fn new(documents: &[Document]) -> Self {
        let mut schema = Schema::default();
        let mut extensions = vec![];
        let mut schema_extensions = vec![];
        for definition in documents.iter().flat_map(|document| &document.definitions) {
            match definition {
                Definition::Type(definition) if definition.extend => extensions.push(definition),
                Definition::Type(definition) => match schema.types.get(&definition.name) {
                    Some(first) => {
                        let note = format!(
                            "`{}` is defined more than once ({} and {}); the first is read",
                            definition.name,
                            place(&first.at),
                            place(&definition.at)
                        );
                        schema.notes.push(note);
                    }
                    None => {
                        schema.types.insert(definition.name.clone(), definition.clone());
                    }
                },
                Definition::Directive(directive) => match schema.directives.get(&directive.name) {
                    Some(first) => {
                        let note = format!(
                            "`@{}` is defined more than once ({} and {}); the first is read",
                            directive.name,
                            place(&first.at),
                            place(&directive.at)
                        );
                        schema.notes.push(note);
                    }
                    None => {
                        schema.directives.insert(directive.name.clone(), directive.clone());
                    }
                },
                Definition::Schema(definition) if definition.extend => schema_extensions.push(definition),
                Definition::Schema(definition) => match &schema.definition {
                    Some(first) => {
                        let note = format!(
                            "The schema is defined more than once ({} and {}); the first is read",
                            place(&first.at),
                            place(&definition.at)
                        );
                        schema.notes.push(note);
                    }
                    None => schema.definition = Some(definition.clone()),
                },
                Definition::Executable(_) => {}
            }
        }
        for extension in extensions {
            schema.extend_type(extension);
        }
        for extension in schema_extensions {
            match &mut schema.definition {
                Some(definition) => {
                    definition.directives.extend(extension.directives.iter().cloned());
                    definition.roots.extend(extension.roots.iter().cloned());
                }
                None => schema.definition = Some(extension.clone()),
            }
        }
        schema
    }

    /// Folds `extension` into the type it extends: its interfaces, directives, fields, input fields, values and
    /// members after the type's own, each only once.
    fn extend_type(&mut self, extension: &TypeDefinition) {
        let Some(base) = self.types.get_mut(&extension.name) else {
            self.types.insert(extension.name.clone(), extension.clone());
            return;
        };
        if base.kind != extension.kind {
            let note = format!(
                "`extend {} {}` at {} extends a type of another kind ({}), so it is left out",
                extension.kind.keyword(),
                extension.name,
                place(&extension.at),
                base.kind.word()
            );
            self.notes.push(note);
            return;
        }
        let mut repeated = vec![];
        for interface in &extension.interfaces {
            if !base.interfaces.contains(interface) {
                base.interfaces.push(interface.clone());
            }
        }
        base.directives.extend(extension.directives.iter().cloned());
        for field in &extension.fields {
            if base.fields.iter().any(|existing| existing.name == field.name) {
                repeated.push(field.name.clone());
            } else {
                base.fields.push(field.clone());
            }
        }
        for field in &extension.input_fields {
            if base.input_fields.iter().any(|existing| existing.name == field.name) {
                repeated.push(field.name.clone());
            } else {
                base.input_fields.push(field.clone());
            }
        }
        for value in &extension.values {
            if base.values.iter().any(|existing| existing.name == value.name) {
                repeated.push(value.name.clone());
            } else {
                base.values.push(value.clone());
            }
        }
        for member in &extension.members {
            if !base.members.contains(member) {
                base.members.push(member.clone());
            }
        }
        for name in repeated {
            let note = format!(
                "`{}.{name}` is declared again at {}; the first is read",
                extension.name,
                place(&extension.at)
            );
            self.notes.push(note);
        }
    }

    /// Its root operation types, by operation, in SDL's order: those the schema definition names; else the types named
    /// `Query`, `Mutation` and `Subscription` that it has, with any that `extend schema` names in their place.
    pub fn roots(&self) -> Vec<(String, String)> {
        let order = |(operation, _): &(String, String)| OPERATIONS.iter().position(|known| known == operation);
        let defined = self.definition.as_ref().filter(|definition| !definition.extend);
        if let Some(definition) = defined.filter(|definition| !definition.roots.is_empty()) {
            let mut roots = definition.roots.clone();
            roots.sort_by_key(order);
            return roots;
        }
        let mut roots: Vec<(String, String)> = DEFAULT_ROOTS
            .iter()
            .filter(|(_, name)| self.types.contains_key(*name))
            .map(|(operation, name)| ((*operation).to_owned(), (*name).to_owned()))
            .collect();
        let extended = self.definition.iter().filter(|definition| definition.extend);
        for (operation, name) in extended.flat_map(|definition| &definition.roots) {
            roots.retain(|(existing, _)| existing != operation);
            roots.push((operation.clone(), name.clone()));
        }
        roots.sort_by_key(order);
        roots
    }
}
