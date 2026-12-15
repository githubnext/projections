//! The schema DSL a `db/schema.rb` is read with: each top-level statement's declaration, by the statement's name.
//! [`Dsl::active_record`] is Active Record's schema dumper's own (and Scenic's views); a gem's statements, or a team's,
//! are declarations of its own beside them.

use super::{Schema, create_enum, create_view, enable_extension};
use super::{add_check_constraint, add_foreign_key, add_index, create_table};
use anyhow::Result;
use projections_extractor_ruby_support::{Call, Expr, inflect::Inflections};
use std::collections::BTreeMap;
use std::rc::Rc;

/// A top-level statement of a schema file, as a declaration reads it.
pub struct Invocation<'s> {
    /// The statement, with its line and text.
    pub expr: &'s Expr,
    /// The call it makes: its name, arguments, options and block.
    pub call: &'s Call,
    /// The application's inflections, which name the columns Rails' defaults derive from a table.
    pub inflections: &'s Inflections,
}

/// How a declaration reads a statement into the schema.
type Read = dyn Fn(&mut Schema, &Invocation<'_>) -> Result<()>;

/// What one statement declares: a table, a view, an index, a key, an enum or an extension.
#[derive(Clone)]
pub struct Declaration {
    pub(super) read: Rc<Read>,
}

impl Declaration {
    /// A declaration read by `read`. A statement it can't read is [`Schema::skip`]ped; an error fails the extraction.
    pub fn new(read: impl Fn(&mut Schema, &Invocation<'_>) -> Result<()> + 'static) -> Self {
        Declaration { read: Rc::new(read) }
    }
}

/// The schema DSL: the declarations of the statements a schema file makes, by name. A statement it has none for is
/// listed in `metadata.skipped`.
#[derive(Clone, Default)]
pub struct Dsl {
    declarations: BTreeMap<String, Declaration>,
}

impl Dsl {
    /// Active Record's: `create_table`, `add_index`, `add_check_constraint`, `add_foreign_key`, `create_enum` and
    /// `enable_extension`, and Scenic's `create_view`.
    pub fn active_record() -> Self {
        let mut dsl = Dsl::default();
        dsl.define("create_table", Declaration::new(create_table));
        dsl.define("enable_extension", Declaration::new(enable_extension));
        dsl.define("create_enum", Declaration::new(create_enum));
        dsl.define("create_view", Declaration::new(create_view));
        dsl.define("add_index", Declaration::new(add_index));
        dsl.define("add_check_constraint", Declaration::new(add_check_constraint));
        dsl.define("add_foreign_key", Declaration::new(add_foreign_key));
        dsl
    }

    /// Defines the statement `name`, replacing any declaration it had.
    pub fn define(&mut self, name: &str, declaration: Declaration) -> &mut Self {
        self.declarations.insert(name.to_owned(), declaration);
        self
    }

    /// Removes the statement `name`, so its uses are skipped.
    pub fn remove(&mut self, name: &str) -> &mut Self {
        self.declarations.remove(name);
        self
    }

    /// The declaration of `name`, if the DSL has one.
    pub fn get(&self, name: &str) -> Option<&Declaration> {
        self.declarations.get(name)
    }

    /// The names of its statements, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.declarations.keys().map(String::as_str)
    }
}
