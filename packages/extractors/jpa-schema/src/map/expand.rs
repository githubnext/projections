//! An entity's persistent attributes, with embedded objects flattened into the
//! attributes they hold, and the overrides (`@AttributeOverride`,
//! `@AssociationOverride`) that rename their columns.

use super::Mapper;
use crate::index::At;
use crate::jpa::{self, Family};
use crate::syntax::{Annotation, Field};
use std::collections::BTreeMap;

/// How deeply embedded objects may nest before flattening stops.
const DEPTH: usize = 8;

/// A field with where it is written.
#[derive(Clone)]
pub(crate) struct Attr<'a> {
    pub field: &'a Field,
    pub at: At<'a>,
}

/// An annotation with where it is written.
pub(super) type Placed<'a> = (&'a Annotation, At<'a>);

/// Overrides by attribute name: `@Column`s and `@JoinColumn`s.
#[derive(Clone, Default)]
pub(super) struct Overrides<'a> {
    columns: BTreeMap<String, Placed<'a>>,
    joins: BTreeMap<String, (Vec<&'a Annotation>, At<'a>)>,
}

impl<'a> Overrides<'a> {
    /// The overrides of the attributes inside the embedded attribute `name`
    /// (`address.city` is `city` there), with `inner`'s own beneath them.
    fn within(&self, name: &str, inner: Overrides<'a>) -> Overrides<'a> {
        let prefix = format!("{name}.");
        let mut merged = inner;
        for (key, value) in &self.columns {
            if let Some(rest) = key.strip_prefix(&prefix) {
                merged.columns.insert(rest.to_owned(), value.clone());
            }
        }
        for (key, value) in &self.joins {
            if let Some(rest) = key.strip_prefix(&prefix) {
                merged.joins.insert(rest.to_owned(), value.clone());
            }
        }
        merged
    }
}

/// A persistent attribute an entity maps, after flattening embedded objects.
#[derive(Clone)]
pub(super) struct Item<'a> {
    pub attr: Attr<'a>,
    /// An `@AttributeOverride`'s `@Column`, which replaces the attribute's own.
    pub column: Option<Placed<'a>>,
    /// An `@AssociationOverride`'s join columns.
    pub joins: Option<(Vec<&'a Annotation>, At<'a>)>,
    /// Whether it is (part of) the primary key: `@Id`, or inside an `@EmbeddedId`.
    pub id: bool,
}

enum Embedding {
    Type(usize),
    Missing,
    None,
}

impl<'a> Mapper<'a> {
    /// A JPA annotation on an attribute's field.
    pub(super) fn field_annotation(&self, attr: &Attr<'a>, simple: &str) -> Option<&'a Annotation> {
        self.annotation(&attr.at, &attr.field.annotations, Family::Persistence, simple, attr.field.parameter)
    }

    /// Whether JPA maps a field: it isn't static, transient, a constant or computed.
    fn persistent(&self, attr: &Attr<'a>) -> bool {
        let field = attr.field;
        let skipped = ["static", "transient", "const"].iter().any(|m| field.has_modifier(m))
            // JPA's `@Transient`, or Kotlin's, which makes the field transient; either must reach the field.
            || self.field_annotation(attr, "Transient").is_some()
            || field.annotations.iter().any(|a| jpa::kotlin_transient(self.index.unit(attr.at.file), a))
            || self.annotation(&attr.at, &field.annotations, Family::Hibernate, "Formula", false).is_some();
        field.ty.is_some() && !skipped
    }

    /// The `@AttributeOverride`s and `@AssociationOverride`s among `annotations`.
    pub(super) fn overrides(&mut self, at: &At<'a>, annotations: &'a [Annotation], parameter: bool) -> Overrides<'a> {
        let index = self.index;
        let local = |name: &str| index.local(at.file, name);
        let names = jpa::Names {
            unit: index.unit(at.file),
            local: &local,
        };
        let mut overrides = Overrides::default();
        let of = |simple: &str, plural: &str| -> Vec<&'a Annotation> {
            let mut found: Vec<&'a Annotation> = annotations
                .iter()
                .filter(|a| names.is(&a.name, Family::Persistence, simple))
                .collect();
            if let Some(list) = jpa::find(names, annotations, Family::Persistence, plural, parameter) {
                found.extend(jpa::nested(jpa::arg(list, "value")));
            }
            found
        };
        for annotation in of("AttributeOverride", "AttributeOverrides") {
            let column = jpa::nested(jpa::arg(annotation, "column")).into_iter().next();
            if let (Some(name), Some(column)) = (self.text(at, Some(annotation), "name"), column) {
                overrides.columns.insert(name, (column, at.clone()));
            }
        }
        for annotation in of("AssociationOverride", "AssociationOverrides") {
            let joins = jpa::nested(jpa::arg(annotation, "joinColumns"));
            if let Some(name) = self.text(at, Some(annotation), "name") {
                overrides.joins.insert(name, (joins, at.clone()));
            }
        }
        overrides
    }

    /// The embeddable type an attribute embeds, if it does.
    fn embedding(&mut self, attr: &Attr<'a>) -> Embedding {
        let explicit = self.field_annotation(attr, "Embedded").is_some() || self.field_annotation(attr, "EmbeddedId").is_some();
        let path = &attr.field.ty.as_ref().expect("persistent fields have types").path;
        match self.index.resolve(&attr.at, path) {
            Some(ty) if explicit || self.type_annotation(ty, "Embeddable").is_some() => Embedding::Type(ty),
            None if explicit => {
                let source = &self.index.sources[attr.at.file].path;
                let line = attr.field.line;
                self.unresolved(format!(
                    "{source}:{line}: {} embeds a type the scanned sources don't declare",
                    attr.field.name
                ));
                Embedding::Missing
            }
            _ => Embedding::None,
        }
    }

    /// The persistent attributes among `attributes`, embedded objects flattened.
    pub(super) fn expand(&mut self, attributes: Vec<Attr<'a>>, overrides: &Overrides<'a>, id: bool, depth: usize) -> Vec<Item<'a>> {
        let mut items = Vec::new();
        let attributes: Vec<Attr<'a>> = attributes.into_iter().filter(|attr| self.persistent(attr)).collect();
        for attr in attributes {
            let is_id = id || self.field_annotation(&attr, "Id").is_some() || self.field_annotation(&attr, "EmbeddedId").is_some();
            match self.embedding(&attr) {
                Embedding::Type(ty) if depth < DEPTH => {
                    let own = self.overrides(&attr.at, &attr.field.annotations, attr.field.parameter);
                    let merged = overrides.within(&attr.field.name, own);
                    let inner = self.own_attributes(ty);
                    items.extend(self.expand(inner, &merged, is_id, depth + 1));
                }
                Embedding::Type(_) | Embedding::Missing => {}
                Embedding::None => items.push(Item {
                    column: overrides.columns.get(&attr.field.name).cloned(),
                    joins: overrides.joins.get(&attr.field.name).cloned(),
                    attr,
                    id: is_id,
                }),
            }
        }
        items
    }
}
