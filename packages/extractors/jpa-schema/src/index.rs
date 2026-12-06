//! Every type the scanned sources declare, by qualified name, and how a name
//! written in one file resolves to one of them: nested types, imports, the
//! file's package and wildcard imports, as the Java and Kotlin compilers look.

mod constants;

pub use constants::Constant;

use crate::syntax::{Field, Kind, TypeDecl, Unit};
use std::collections::BTreeMap;

/// A parsed source file and its repository-relative path.
pub struct Source {
    pub path: String,
    pub unit: Unit,
}

/// A declared type with where it is declared: its file, and the types enclosing it, outermost first.
pub struct Declared<'a> {
    pub file: usize,
    pub decl: &'a TypeDecl,
    pub qualified: String,
    pub outer: Vec<&'a TypeDecl>,
}

/// Where a name is written: a file, and the types enclosing it (innermost last).
#[derive(Clone)]
pub struct At<'a> {
    pub file: usize,
    pub scope: Vec<&'a TypeDecl>,
}

pub struct Index<'a> {
    pub sources: &'a [Source],
    pub types: Vec<Declared<'a>>,
    by_name: BTreeMap<String, usize>,
}

fn declare<'a>(types: &mut Vec<Declared<'a>>, file: usize, prefix: &str, outer: &[&'a TypeDecl], decl: &'a TypeDecl) {
    let qualified = if prefix.is_empty() {
        decl.name.clone()
    } else {
        format!("{prefix}.{}", decl.name)
    };
    let mut scope = outer.to_vec();
    types.push(Declared {
        file,
        decl,
        qualified: qualified.clone(),
        outer: outer.to_vec(),
    });
    scope.push(decl);
    for nested in &decl.nested {
        declare(types, file, &qualified, &scope, nested);
    }
}

impl<'a> Index<'a> {
    pub fn new(sources: &'a [Source]) -> Self {
        let mut types = Vec::new();
        for (file, source) in sources.iter().enumerate() {
            for decl in &source.unit.types {
                declare(&mut types, file, &source.unit.package, &[], decl);
            }
        }
        let mut by_name = BTreeMap::new();
        for (index, declared) in types.iter().enumerate() {
            // The first file in path order wins a name two declare.
            by_name.entry(declared.qualified.clone()).or_insert(index);
        }
        Index { sources, types, by_name }
    }

    pub fn unit(&self, file: usize) -> &'a Unit {
        &self.sources[file].unit
    }

    /// Where the members of a declared type are written: inside it.
    pub fn inside(&self, index: usize) -> At<'a> {
        let declared = &self.types[index];
        let mut scope = declared.outer.clone();
        scope.push(declared.decl);
        At {
            file: declared.file,
            scope,
        }
    }

    pub fn find(&self, qualified: &str) -> Option<usize> {
        self.by_name.get(qualified).copied()
    }

    /// The qualified names a simple name may stand for at `at`, most specific first.
    fn candidates(&self, at: &At<'a>, name: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (depth, decl) in at.scope.iter().enumerate().rev() {
            let enclosing = self.qualified_scope(at, depth);
            if decl.name == name {
                found.push(enclosing.clone());
            }
            if decl.nested.iter().any(|nested| nested.name == name) {
                found.push(format!("{enclosing}.{name}"));
            }
        }
        let unit = self.unit(at.file);
        // An explicit import decides the name, whether or not the sources declare what it imports.
        let explicit = unit
            .imports
            .iter()
            .find(|import| !import.wildcard && import.alias.as_deref().or_else(|| import.path.rsplit('.').next()) == Some(name));
        if let Some(import) = explicit {
            found.push(import.path.clone());
            return found;
        }
        found.push(if unit.package.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", unit.package)
        });
        for import in unit.imports.iter().filter(|import| import.wildcard) {
            found.push(format!("{}.{name}", import.path));
        }
        found.push(name.to_owned());
        found
    }

    /// The qualified name of the scope's type at `depth`.
    fn qualified_scope(&self, at: &At<'a>, depth: usize) -> String {
        let package = &self.unit(at.file).package;
        let names = at.scope[..=depth].iter().map(|decl| decl.name.as_str());
        std::iter::once(package.as_str())
            .filter(|package| !package.is_empty())
            .chain(names)
            .collect::<Vec<_>>()
            .join(".")
    }

    /// The scanned type a (possibly qualified) name written at `at` refers to.
    pub fn resolve(&self, at: &At<'a>, path: &[String]) -> Option<usize> {
        let (first, rest) = path.split_first()?;
        self.candidates(at, first).into_iter().find_map(|base| {
            let name = std::iter::once(base).chain(rest.iter().cloned()).collect::<Vec<_>>().join(".");
            self.find(&name)
        })
    }

    /// Whether a simple type name written at `at` is taken by a type in scope there (an
    /// enclosing type, a member type of one, or a type of the file or its package)
    /// before any wildcard import, as the compilers resolve names.
    pub fn local(&self, at: &At<'a>, name: &str) -> bool {
        let unit = self.unit(at.file);
        let qualified = if unit.package.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", unit.package)
        };
        crate::jpa::in_scope(unit, &at.scope, name) || self.find(&qualified).is_some()
    }

    /// A field of a declared type or its companion object, with where it is written.
    pub fn field(&self, index: usize, name: &str) -> Option<(&'a Field, At<'a>)> {
        let decl = self.types[index].decl;
        if let Some(field) = decl.fields.iter().find(|field| field.name == name) {
            return Some((field, self.inside(index)));
        }
        // A companion object, named or not.
        let companion = decl
            .nested
            .iter()
            .find(|nested| nested.kind == Kind::Object && nested.modifiers.iter().any(|m| m == "companion"))?;
        let field = companion.fields.iter().find(|field| field.name == name)?;
        let mut at = self.inside(index);
        at.scope.push(companion);
        Some((field, at))
    }
}
