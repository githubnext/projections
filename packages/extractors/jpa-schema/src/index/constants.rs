//! Constant names in annotation arguments, such as `@Table(name = Tables.OWNERS)`,
//! resolved to the strings or numbers they hold.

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

    /// A field named `name` visible at `at`: in an enclosing type (or its companion),
    /// a Kotlin top-level property of the file, or one a static or Kotlin import names.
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
        let import = unit
            .imports
            .iter()
            .find(|import| !import.wildcard && import.alias.as_deref().or_else(|| import.path.rsplit('.').next()) == Some(name))?;
        let (owner, member) = import.path.rsplit_once('.')?;
        match self.find(owner) {
            Some(index) => self.field(index, member),
            None => self.top_level(owner, member),
        }
    }

    /// The field a (possibly qualified) constant name written at `at` refers to.
    fn constant(&self, at: &At<'a>, path: &[String]) -> Option<(&'a Field, At<'a>)> {
        match path {
            [name] => self.visible(at, name),
            [owner @ .., name] => self.resolve(at, owner).and_then(|index| self.field(index, name)),
            [] => None,
        }
    }

    fn text_at(&self, at: &At<'a>, expr: &Expr, depth: usize) -> Option<String> {
        match expr {
            Expr::Str(text) | Expr::Num(text) => Some(text.clone()),
            Expr::Concat(parts) => parts.iter().map(|part| self.text_at(at, part, depth)).collect(),
            Expr::Path(path) if depth < DEPTH => {
                let (field, at) = self.constant(at, path)?;
                self.text_at(&at, field.value.as_ref()?, depth + 1)
            }
            _ => None,
        }
    }

    /// The string a constant expression written at `at` holds, following
    /// constant names; `None` when it isn't one this reader can evaluate.
    pub fn text(&self, at: &At<'a>, expr: &Expr) -> Option<String> {
        self.text_at(at, expr, 0)
    }

    /// The integer a constant expression written at `at` holds.
    pub fn integer(&self, at: &At<'a>, expr: &Expr) -> Option<i64> {
        let text = match expr {
            Expr::Num(text) => text.clone(),
            Expr::Path(_) => self.text(at, expr)?,
            _ => return None,
        };
        let digits: String = text.chars().filter(|c| *c != '_').collect();
        digits.trim_end_matches(['L', 'l']).parse().ok()
    }
}
