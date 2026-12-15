//! The schema DSL a [`Reader`] reads schema blocks with: each macro by its name. [`Dsl::ecto`] is `Ecto.Schema`'s
//! own; a team's field macros are macros of its own beside them.

use super::{Invocation, Reader, Schema, Within};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How a macro reads an invocation into the schema being read.
type Read = dyn Fn(&mut Reader<'_>, &mut Schema, &Invocation<'_>, &Within<'_>);

/// One macro of the schema DSL.
#[derive(Clone)]
pub struct Macro {
    pub(super) read: Rc<Read>,
}

impl Macro {
    /// A macro read by `read`.
    pub fn new(read: impl Fn(&mut Reader<'_>, &mut Schema, &Invocation<'_>, &Within<'_>) + 'static) -> Self {
        Macro { read: Rc::new(read) }
    }
}

/// The schema DSL: the macros a schema block calls, by name. One it doesn't have is a condition or another library's
/// macro ([`Reader::unknown`]).
#[derive(Clone, Default)]
pub struct Dsl {
    macros: BTreeMap<String, Macro>,
}

/// `Ecto.Schema`'s association and embed macros.
const ASSOCIATIONS: [&str; 6] = ["belongs_to", "has_one", "has_many", "many_to_many", "embeds_one", "embeds_many"];

impl Dsl {
    /// `Ecto.Schema`'s DSL: `field`, `timestamps`, the associations and the embeds.
    pub fn ecto() -> Self {
        let mut dsl = Dsl::default();
        dsl.define(
            "field",
            Macro::new(|reader, schema, call, within| reader.field(schema, call, within)),
        );
        dsl.define(
            "timestamps",
            Macro::new(|reader, schema, call, within| reader.timestamps(schema, call, within)),
        );
        for name in ASSOCIATIONS {
            dsl.define(
                name,
                Macro::new(move |reader, schema, call, within| reader.association(schema, call, within, name)),
            );
        }
        dsl
    }

    /// Defines the macro `name`, replacing any it had.
    pub fn define(&mut self, name: &str, r#macro: Macro) -> &mut Self {
        self.macros.insert(name.to_owned(), r#macro);
        self
    }

    /// Removes the macro `name`, so its uses are listed as unread (or, with a block, read as a condition's).
    pub fn remove(&mut self, name: &str) -> &mut Self {
        self.macros.remove(name);
        self
    }

    /// The macro `name`, if the DSL has it.
    pub fn get(&self, name: &str) -> Option<&Macro> {
        self.macros.get(name)
    }

    /// The names of its macros, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.macros.keys().map(String::as_str)
    }
}
