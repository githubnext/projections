//! Constant names in annotation arguments, such as `@Table(name = Tables.OWNERS)`,
//! resolved to the values they hold.

mod value;

pub use value::Constant;

use super::{At, Index};
use crate::syntax::{Expr, Field};

/// How many constants may refer through each other before resolution gives up.
const DEPTH: usize = 8;

impl<'a> Index<'a> {
    /// A Kotlin top-level property `member` of a file in `package`.
    fn top_level(&self, package: &str, member: &str) -> Option<(&'a Field, At<'a>)> {
        self.sources.iter().enumerate().find_map(|(file, source)| {
            let field = source.unit.properties.iter().find(|f| f.name == member)?;
            (source.unit.package == package).then(|| (field, At { file, scope: vec![] }))
        })
    }

    /// `member` of what an import names: a type's field, or a Kotlin top-level property of a package.
    fn member(&self, owner: &str, member: &str) -> Option<(&'a Field, At<'a>)> {
        match self.find(owner) {
            Some(index) => self.field(index, member),
            None => self.top_level(owner, member),
        }
    }

    /// A field named `name` visible at `at`, as the compilers look: an enclosing type
    /// (or its companion), a Kotlin top-level property of the file, one an explicit
    /// (static) import names, one of the file's package, then one of a wildcard import.
    fn visible(&self, at: &At<'a>, name: &str) -> Option<(&'a Field, At<'a>)> {
        for depth in (0..at.scope.len()).rev() {
            let qualified = self.qualified_scope(at, depth);
            if let Some(found) = self.find(&qualified).and_then(|index| self.field(index, name)) {
                return Some(found);
            }
        }
        let unit = self.unit(at.file);
        if let Some(field) = unit.properties.iter().find(|field| field.name == name) {
            return Some((
                field,
                At {
                    file: at.file,
                    scope: vec![],
                },
            ));
        }
        let explicit = unit
            .imports
            .iter()
            .find(|import| !import.wildcard && import.alias.as_deref().or_else(|| import.path.rsplit('.').next()) == Some(name));
        if let Some(import) = explicit {
            let (owner, member) = import.path.rsplit_once('.')?;
            return self.member(owner, member);
        }
        self.top_level(&unit.package, name).or_else(|| {
            unit.imports
                .iter()
                .filter(|import| import.wildcard)
                .find_map(|import| self.member(&import.path, name))
        })
    }

    /// The field a (possibly qualified) constant name written at `at` refers to.
    fn constant(&self, at: &At<'a>, path: &[String]) -> Option<(&'a Field, At<'a>)> {
        match path {
            [name] => self.visible(at, name),
            [owner @ .., name] => self.resolve(at, owner).and_then(|index| self.field(index, name)),
            [] => None,
        }
    }

    fn value_at(&self, at: &At<'a>, expr: &Expr, depth: usize) -> Option<Constant> {
        match expr {
            Expr::Str(text) => Some(Constant::Str(text.clone())),
            Expr::Num(text) => value::integer(text, self.unit(at.file).kotlin),
            Expr::Bool(value) => Some(Constant::Bool(*value)),
            Expr::Template(parts) => {
                let texts = parts.iter().map(|part| self.value_at(at, part, depth).map(|value| value.display()));
                texts.collect::<Option<String>>().map(Constant::Str)
            }
            Expr::Concat(parts) => {
                let mut values = parts.iter().map(|part| self.value_at(at, part, depth));
                let first = values.next()??;
                values.try_fold(first, |sum, value| sum.plus(value?))
            }
            Expr::Path(path) if depth < DEPTH => {
                let (field, at) = self.constant(at, path)?;
                let value = self.value_at(&at, field.value.as_ref()?, depth + 1)?;
                value.declared(field.ty.as_ref().map(|ty| ty.simple()))
            }
            _ => None,
        }
    }

    /// The value a constant expression written at `at` holds, following constant
    /// names; `None` when it isn't one this reader can evaluate.
    pub fn value(&self, at: &At<'a>, expr: &Expr) -> Option<Constant> {
        self.value_at(at, expr, 0)
    }

    /// The string a constant expression written at `at` holds.
    pub fn text(&self, at: &At<'a>, expr: &Expr) -> Option<String> {
        match self.value(at, expr)? {
            Constant::Str(text) => Some(text),
            _ => None,
        }
    }
}
