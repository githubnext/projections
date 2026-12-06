//! Which annotations are JPA's: those of `javax.persistence` or
//! `jakarta.persistence`, written qualified or imported (one by one, with a
//! wildcard, or under a Kotlin alias). Hibernate's and Bean Validation's few
//! that shape the schema are recognized the same way. An `@Entity` from
//! anywhere else, such as another data store's, isn't read.

mod types;

use crate::syntax::{Annotation, Expr, TypeDecl, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Persistence,
    Hibernate,
    Validation,
}

const PACKAGES: [(&str, Family); 5] = [
    ("javax.persistence", Family::Persistence),
    ("jakarta.persistence", Family::Persistence),
    ("org.hibernate.annotations", Family::Hibernate),
    ("javax.validation.constraints", Family::Validation),
    ("jakarta.validation.constraints", Family::Validation),
];

fn family(package: &str) -> Option<Family> {
    PACKAGES.iter().find(|(name, _)| *name == package).map(|(_, family)| *family)
}

/// Whether a type named `name` of `unit` is in scope within `scope`, the types
/// enclosing what is written there (outermost first): one of them, a member type
/// of one, or a top-level type of the file. A type nested in another, unrelated
/// type isn't.
pub fn in_scope(unit: &Unit, scope: &[&TypeDecl], name: &str) -> bool {
    scope
        .iter()
        .any(|decl| decl.name == name || decl.nested.iter().any(|nested| nested.name == name))
        || unit.types.iter().any(|decl| decl.name == name)
}

/// Whether a simple name is a type the compilers find before wildcard imports:
/// one its file or (by `package`) its package declares.
pub type Local<'b> = &'b dyn Fn(&str) -> bool;

/// The family and simple name of the annotation type `name`, written in `unit`,
/// refers to; `local` says which simple names a declaration of the file or its
/// package takes before any wildcard import.
pub fn qualified<'a>(unit: &'a Unit, name: &'a str, local: Local<'_>) -> Option<(Family, &'a str)> {
    if let Some((package, simple)) = name.rsplit_once('.') {
        return Some((family(package)?, simple));
    }
    let explicit = unit
        .imports
        .iter()
        .find(|import| !import.wildcard && import.alias.as_deref().or_else(|| import.path.rsplit('.').next()) == Some(name));
    if let Some(import) = explicit {
        let (package, simple) = import.path.rsplit_once('.')?;
        return Some((family(package)?, simple));
    }
    // A wildcard import brings in the name only from the package that declares it, unless a local type takes it.
    if local(name) {
        return None;
    }
    unit.imports
        .iter()
        .filter(|import| import.wildcard)
        .filter_map(|import| family(&import.path))
        .find(|family| types::declares(*family, name))
        .map(|family| (family, name))
}

/// Whether an annotation is Kotlin's `@Transient` (`kotlin.jvm.Transient`, which
/// Kotlin imports by default, or an alias of it) on the field, which makes it transient.
pub fn kotlin_transient(unit: &Unit, annotation: &Annotation) -> bool {
    if !unit.kotlin || !matches!(annotation.target.as_deref(), None | Some("field")) {
        return false;
    }
    let name = annotation.name.as_str();
    let explicit = unit
        .imports
        .iter()
        .find(|import| !import.wildcard && import.alias.as_deref().or_else(|| import.path.rsplit('.').next()) == Some(name));
    match explicit {
        Some(import) => import.path == "kotlin.jvm.Transient",
        None => matches!(name, "Transient" | "jvm.Transient" | "kotlin.jvm.Transient"),
    }
}

/// Whether an annotation reaches the field JPA reads. Kotlin puts one without a
/// use-site target on a constructor parameter when its type allows that, as Bean
/// Validation's do, and JPA's don't; `@get:` and other targets aren't the field.
fn reaches_field(annotation: &Annotation, family: Family, parameter: bool) -> bool {
    match annotation.target.as_deref() {
        None => !(parameter && family == Family::Validation),
        Some(target) => target == "field",
    }
}

/// Where annotation names are written: a file, and which simple names a type of
/// the file or its package takes before wildcard imports.
#[derive(Clone, Copy)]
pub struct Names<'b> {
    pub unit: &'b Unit,
    pub local: Local<'b>,
}

impl Names<'_> {
    /// Whether the annotation type `name` is `simple` of `family`.
    pub fn is(&self, name: &str, family: Family, simple: &str) -> bool {
        qualified(self.unit, name, self.local) == Some((family, simple))
    }
}

/// The annotation `simple` of `family` among `annotations`, written where `names` says.
pub fn find<'b>(names: Names<'_>, annotations: &'b [Annotation], family: Family, simple: &str, parameter: bool) -> Option<&'b Annotation> {
    annotations
        .iter()
        .find(|annotation| reaches_field(annotation, family, parameter) && names.is(&annotation.name, family, simple))
}

/// An annotation's argument by name; `value` is also the single unnamed one.
pub fn arg<'b>(annotation: &'b Annotation, name: &str) -> Option<&'b Expr> {
    annotation
        .args
        .iter()
        .find(|arg| arg.name.as_deref() == Some(name) || (name == "value" && arg.name.is_none()))
        .map(|arg| &arg.value)
}

/// The annotations an argument holds: one, or an array of them.
pub fn nested(expr: Option<&Expr>) -> Vec<&Annotation> {
    match expr {
        Some(Expr::Annotation(annotation)) => vec![annotation],
        Some(Expr::Array(items)) => items.iter().flat_map(|item| nested(Some(item))).collect(),
        _ => Vec::new(),
    }
}

/// An enum constant's name: `IDENTITY` for `GenerationType.IDENTITY`.
pub fn constant(expr: Option<&Expr>) -> Option<&str> {
    match expr {
        Some(Expr::Path(path)) => path.last().map(String::as_str),
        _ => None,
    }
}

/// The type a class literal names: `Owner` for `Owner.class` or `Owner::class`.
pub fn class(expr: Option<&Expr>) -> Option<&[String]> {
    match expr {
        Some(Expr::Class(path)) => Some(path),
        _ => None,
    }
}

/// The items of an argument that may be one value or an array of them.
pub fn items(expr: Option<&Expr>) -> Vec<&Expr> {
    match expr {
        Some(Expr::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
        None => Vec::new(),
    }
}
