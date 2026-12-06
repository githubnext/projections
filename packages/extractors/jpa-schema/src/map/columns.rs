//! Basic attributes' columns: names, types, nullability, lengths, generation,
//! enums, and the discriminator column of single-table inheritance.

use super::expand::Item;
use super::ids::Shape;
use super::{Mapped, Mapper};
use crate::index::At;
use crate::jpa::{self, Family};
use crate::model::{Column, Enumeration, Key, KeyKind, TableKey};
use crate::syntax::{Annotation, Kind, TypeRef};

const JAVA_PRIMITIVES: [&str; 8] = ["boolean", "byte", "char", "short", "int", "long", "float", "double"];
/// Kotlin's types that compile to JVM primitives when they aren't nullable.
const KOTLIN_PRIMITIVES: [&str; 8] = ["Boolean", "Byte", "Char", "Short", "Int", "Long", "Float", "Double"];

/// Whether a field of this type can't hold null: a JVM primitive.
fn primitive(ty: &TypeRef, kotlin: bool) -> bool {
    let plain = ty.array == 0 && ty.args.is_empty() && ty.path.len() == 1;
    if kotlin {
        // `kotlin.Int` is `Int`.
        let builtin = plain || (ty.array == 0 && ty.args.is_empty() && ty.path.len() == 2 && ty.path[0] == "kotlin");
        builtin && !ty.nullable && KOTLIN_PRIMITIVES.contains(&ty.simple())
    } else {
        plain && JAVA_PRIMITIVES.contains(&ty.simple())
    }
}

fn string(ty: &TypeRef) -> bool {
    ty.array == 0 && ty.args.is_empty() && matches!(ty.path.join(".").as_str(), "String" | "java.lang.String" | "kotlin.String")
}

impl<'a> Mapper<'a> {
    /// An item's `@Column`, its override's or its own, with where it is written.
    fn column_annotation(&self, item: &Item<'a>) -> (Option<&'a Annotation>, At<'a>) {
        match &item.column {
            Some((annotation, at)) => (Some(*annotation), at.clone()),
            None => (self.field_annotation(&item.attr, "Column"), item.attr.at.clone()),
        }
    }

    /// A column storing an enum: its storage, and the enum when the sources declare it.
    fn enumerate(&mut self, item: &Item<'a>, ty: &TypeRef, column: &mut Column) {
        let attr = &item.attr;
        let storage = self
            .field_annotation(attr, "Enumerated")
            .map(|annotation| jpa::constant(jpa::arg(annotation, "value")).unwrap_or("ORDINAL").to_owned());
        let converted = self.field_annotation(attr, "Convert").is_some();
        let declared = self
            .index
            .resolve(&attr.at, &ty.path)
            .filter(|found| self.index.types[*found].decl.kind == Kind::Enum && !converted);
        if let Some(found) = declared {
            let declared = &self.index.types[found];
            let span = self.span(&self.index.inside(found), declared.decl.line);
            self.schema.enums.entry(declared.qualified.clone()).or_insert_with(|| Enumeration {
                name: declared.decl.name.clone(),
                values: declared.decl.constants.clone(),
                span,
            });
            column.enumeration = Some(declared.qualified.clone());
            column.enumerated = Some(storage.unwrap_or_else(|| "ORDINAL".to_owned()));
        } else {
            column.enumerated = storage;
        }
    }

    /// The column of a basic attribute of type `ty`, and whether `@Column(unique)` makes it unique.
    fn basic(&mut self, item: &Item<'a>, ty: &TypeRef, forced: bool) -> (Column, bool) {
        let attr = &item.attr;
        let (annotation, at) = self.column_annotation(item);
        let logical = self.logical(item);
        let mut column = Column::new(self.naming.physical(&logical), ty.display(), self.span(&attr.at, attr.field.line));
        let kotlin = self.index.unit(attr.at.file).kotlin;
        let basic = self.field_annotation(attr, "Basic");
        let optional = self.flag(&attr.at, basic, "optional");
        let declared = self.flag(&at, annotation, "nullable");
        let required = item.id || primitive(ty, kotlin) || declared == Some(false) || optional == Some(false) || self.not_null(attr);
        column.nullable = (forced && !item.id) || !required;
        column.precision = self.integer(&at, annotation, "precision").filter(|value| *value > 0);
        column.scale = self.integer(&at, annotation, "scale").filter(|value| *value > 0);
        column.definition = self.text(&at, annotation, "columnDefinition");
        column.lob = self.field_annotation(attr, "Lob").is_some();
        self.enumerate(item, ty, &mut column);
        // The length of a string, an enum stored by name or an array, unless a definition or large object type
        // replaces it; a string's is 255 unless declared.
        let sized = string(ty) || ty.array > 0 || column.enumerated.as_deref() == Some("STRING");
        if sized && column.definition.is_none() && !column.lob {
            let declared = self.integer(&at, annotation, "length");
            column.length = declared.or(string(ty).then_some(255));
        }
        column.generated = self
            .field_annotation(attr, "GeneratedValue")
            .map(|g| jpa::constant(jpa::arg(g, "strategy")).unwrap_or("AUTO").to_owned());
        column.version = self.field_annotation(attr, "Version").is_some();
        let default = self.annotation(&attr.at, &attr.field.annotations, Family::Hibernate, "ColumnDefault", false);
        column.default = self.text(&attr.at, default, "value");
        let unique = self.flag(&at, annotation, "unique") == Some(true);
        (column, unique)
    }

    /// Adds a basic attribute's column (and its unique key) to `table`; its name.
    pub(super) fn add_basic(&mut self, table: &TableKey, item: &Item<'a>, ty: &TypeRef, forced: bool) -> String {
        let (column, unique) = self.basic(item, ty, forced);
        let (name, span) = (column.name.clone(), column.span);
        if let Some(table) = self.schema.table_mut(table) {
            table.add(column);
            if unique {
                table.add_key(Key {
                    kind: KeyKind::Unique,
                    name: None,
                    columns: vec![name.clone()],
                    orders: None,
                    index: false,
                    span,
                });
            }
        }
        name
    }

    /// Whether Bean Validation's `@NotNull` on the field makes an attribute's columns required.
    pub(super) fn not_null(&self, attr: &super::expand::Attr<'a>) -> bool {
        let field = attr.field;
        self.annotation(&attr.at, &field.annotations, Family::Validation, "NotNull", field.parameter)
            .is_some()
    }

    /// Whether a basic attribute refers to entities without a relationship annotation, which maps no column.
    pub(super) fn refers_to_entity(&self, item: &Item<'a>) -> bool {
        let Some(ty) = item.attr.field.ty.as_ref() else { return true };
        let element = ty.args.last().unwrap_or(ty);
        self.index
            .resolve(&item.attr.at, &element.path)
            .is_some_and(|found| self.by_type.contains_key(&found))
    }

    /// The first pass: an entity's basic columns, primary key, discriminator and declared keys.
    pub(super) fn columns(&mut self, mapped: &Mapped<'a>) {
        for item in &mapped.items {
            if self.shape(&item.attr) == Shape::Basic && !self.refers_to_entity(item) {
                let ty = item.attr.field.ty.clone().expect("persistent fields have types");
                self.add_basic(&mapped.table, item, &ty, mapped.nullable);
            }
        }
        self.primary_key(mapped);
        self.discriminator(mapped);
        let ty = self.entities[mapped.entity].ty;
        let at = self.index.inside(ty);
        let span = self.span(&at, self.index.types[ty].decl.line);
        let table = self.type_annotation(ty, "Table");
        self.declared_keys(&mapped.table, &at, table, span);
    }
}
