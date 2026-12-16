//! What passes share ([`Api`]): the schema, the declarations read from it and the relationships between them; the
//! passes themselves ([`Pass`], [`Passes`]) and [`defaults`], the `graphql-schema` built-in.

use crate::declarations;
use crate::schema::Schema;
use crate::syntax::Directive;
use anyhow::{Result, bail};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Reads the schema's root operation types, as the `schema` declaration.
pub const PASS_SCHEMA: &str = "schema";
/// Reads each named type, and the fields, input fields and enum values it declares, which it contains.
pub const PASS_TYPES: &str = "types";
/// Reads each directive definition.
pub const PASS_DIRECTIVES: &str = "directives";

/// One declaration of the schema, an `api/v0` entity, with the directives applied to it and its description, as the
/// documents write them, so a pass reads a convention kept there (an `@internal` directive, an owner in a
/// description).
pub struct Declaration {
    pub entity: Value,
    pub directives: Vec<Directive>,
    pub description: Option<String>,
}

impl Declaration {
    /// A declaration without directives or a description.
    pub fn new(entity: Value) -> Self {
        Declaration {
            entity,
            directives: vec![],
            description: None,
        }
    }

    /// Its ID.
    pub fn id(&self) -> &str {
        self.entity["id"].as_str().unwrap_or_default()
    }

    /// The directive named `name` applied to it (without its `@`), if it has one.
    pub fn directive(&self, name: &str) -> Option<&Directive> {
        self.directives.iter().find(|directive| directive.name == name)
    }

    /// Adds the attribute `name`, `value` to its `data.attributes`, after the others.
    pub fn attribute(&mut self, name: &str, value: &str) {
        let data = &mut self.entity["data"];
        if !data["attributes"].is_array() {
            data["attributes"] = json!([]);
        }
        let attributes = data["attributes"].as_array_mut().expect("an array");
        attributes.push(json!({"name": name, "value": value}));
    }
}

/// What passes share: the schema, the declarations they read (in the order they read them), the relationships
/// between them, and more metadata.
pub struct Api {
    pub schema: Schema,
    pub declarations: Vec<Declaration>,
    pub relationships: Vec<Value>,
    /// More metadata of the extraction, beside its files, ecosystem and limitations.
    pub metadata: Map<String, Value>,
}

impl Api {
    /// The declaration with the ID `id`, if there is one.
    pub fn declaration(&mut self, id: &str) -> Option<&mut Declaration> {
        self.declarations.iter_mut().find(|declaration| declaration.id() == id)
    }

    /// Removes the declaration `id`, the members it contains (a type's fields and values), and every relationship to
    /// or from them.
    pub fn remove(&mut self, id: &str) {
        let mut removed = BTreeSet::from([id.to_owned()]);
        loop {
            let contained: Vec<String> = self
                .relationships
                .iter()
                .filter(|r| r["kind"] == "contains" && r["from"].as_str().is_some_and(|from| removed.contains(from)))
                .filter_map(|r| r["to"].as_str().map(str::to_owned))
                .filter(|to| !removed.contains(to))
                .collect();
            if contained.is_empty() {
                break;
            }
            removed.extend(contained);
        }
        self.declarations.retain(|declaration| !removed.contains(declaration.id()));
        self.relationships.retain(|r| {
            let touches = |end: &str| r[end].as_str().is_some_and(|id| removed.contains(id));
            !touches("from") && !touches("to")
        });
    }
}

/// How a pass runs.
type Run = dyn Fn(&mut Api) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Api) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
        }
    }

    /// Runs it over `api`. Its failure is the extraction's, as it is.
    pub(crate) fn run(&self, api: &mut Api) -> Result<()> {
        (self.run)(api)
    }
}

/// An ordered composition.
#[derive(Default)]
pub struct Passes(pub Vec<Pass>);

impl Passes {
    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|pass| pass.name == name)
    }

    /// A pass that fails the composition: it was to put a pass `place` (before, after, …) one named `name` it lacks.
    fn missing(mut self, place: &str, name: &str) -> Self {
        let names: Vec<String> = self.0.iter().map(|pass| pass.name.clone()).collect();
        let (place, name) = (place.to_owned(), name.to_owned());
        self.0.push(Pass::new(&format!("missing {name}"), move |_| {
            bail!(
                "the composition was to run a pass {place} `{name}`, which it doesn't have; its passes are {}",
                names.join(", ")
            )
        }));
        self
    }

    /// These passes with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the passes it has.
    pub fn before(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("before", name);
        };
        self.0.splice(at..at, add);
        self
    }

    /// These passes with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("after", name);
        };
        self.0.splice(at + 1..at + 1, add);
        self
    }

    /// These passes with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(mut self, name: &str, with: Pass) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("in place of", name);
        };
        self.0[at] = with;
        self
    }

    /// These passes without the one named `name`. Without one, the composition fails when it runs.
    pub fn without(mut self, name: &str) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("without", name);
        };
        self.0.remove(at);
        self
    }
}

/// The `graphql-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes(vec![
        Pass::new(PASS_SCHEMA, |api| {
            if let Some(declaration) = declarations::schema(&api.schema) {
                api.declarations.push(declaration);
            }
            Ok(())
        }),
        Pass::new(PASS_TYPES, |api| {
            let (declarations, relationships) = declarations::types(&api.schema);
            api.declarations.extend(declarations);
            api.relationships.extend(relationships);
            Ok(())
        }),
        Pass::new(PASS_DIRECTIVES, |api| {
            let declarations = declarations::directives(&api.schema);
            api.declarations.extend(declarations);
            Ok(())
        }),
    ])
}
