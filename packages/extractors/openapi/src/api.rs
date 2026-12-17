//! What passes share ([`Api`]): the document, the declarations read from it and the relationships between them; the
//! passes themselves ([`Pass`], [`Passes`]) and [`defaults`], the `openapi-spec` built-in.

use crate::document::Document;
use crate::{operations, schemas, security, shared};
use anyhow::{Result, bail};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Keeps the `x-` extensions `inputs.extensions` names as attributes: sugar over [`Document::keep_extensions`], so it
/// runs before the passes that read declarations.
pub const PASS_EXTENSIONS: &str = "extensions";
/// Reads each operation and webhook, and the members it declares in place.
pub const PASS_OPERATIONS: &str = "operations";
/// Reads each shared parameter, request body and response.
pub const PASS_SHARED: &str = "shared";
/// Reads each named schema, its properties and an enum's values.
pub const PASS_SCHEMAS: &str = "schemas";
/// Reads each security scheme.
pub const PASS_SECURITY: &str = "security";

/// One declaration of the API, an `api/v0` entity, and the object of the document it was read from, when it has one
/// of its own: an operation, a parameter, a property's schema, a shared component or a security scheme. An extension
/// reads what its convention keeps there, such as an `x-` extension. An inline object that several media types of one
/// body or response declare alike is read once, as members of the first media type in name order: their `object` is
/// that media type's, so a convention that differs between the media types reads the first one's.
pub struct Declaration<'a> {
    pub entity: Value,
    pub object: Option<&'a Value>,
}

impl<'a> Declaration<'a> {
    /// A declaration read from `object`.
    pub fn of(entity: Value, object: &'a Value) -> Self {
        Declaration {
            entity,
            object: Some(object),
        }
    }

    /// A declaration without an object of its own, such as an enum's value.
    pub fn new(entity: Value) -> Self {
        Declaration { entity, object: None }
    }

    /// Its ID.
    pub fn id(&self) -> &str {
        self.entity["id"].as_str().unwrap_or_default()
    }

    /// Adds the attribute `name`, `value` to its `data.attributes`, after its others but before the quiet ones (the
    /// `format` and `pattern` details), where the built-in writes the `x-` extensions it keeps.
    pub fn attribute(&mut self, name: &str, value: &str) {
        let data = &mut self.entity["data"];
        if !data["attributes"].is_array() {
            data["attributes"] = json!([]);
        }
        let attributes = data["attributes"].as_array_mut().expect("an array");
        let at = attributes
            .iter()
            .position(|attribute| attribute["quiet"] == json!(true))
            .unwrap_or(attributes.len());
        attributes.insert(at, json!({"name": name, "value": value}));
    }
}

/// What passes share: the document, the declarations they read (in the order they read them) and the relationships
/// between them, and more metadata.
pub struct Api<'a> {
    pub document: Document<'a>,
    /// The document's path, which evidence names.
    pub source: String,
    pub declarations: Vec<Declaration<'a>>,
    pub relationships: Vec<Value>,
    /// More metadata of the extraction, beside the document, its specification, title and version, and the limitations.
    pub metadata: Map<String, Value>,
}

impl<'a> Api<'a> {
    /// The declaration with the ID `id`, if there is one.
    pub fn declaration(&mut self, id: &str) -> Option<&mut Declaration<'a>> {
        self.declarations.iter_mut().find(|declaration| declaration.id() == id)
    }

    /// Removes the declaration `id`, the members it contains (an operation's parameters, a schema's properties),
    /// through any depth, and every relationship to or from them.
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
type Run = dyn Fn(&mut Api<'_>) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
    /// What's wrong with the composition, for the pass that reports it, which no name finds.
    failure: Option<String>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Api<'_>) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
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
        self.0.iter().position(|pass| pass.failure.is_none() && pass.name == name)
    }

    /// A pass that fails the composition before any other runs: it was to put a pass `place` (before, after, …) one
    /// named `name` it lacks, so no other pass's failure comes first.
    /// The first such failure stands: a later one doesn't replace it.
    fn missing(mut self, place: &str, name: &str) -> Self {
        if self.0.iter().any(|pass| pass.failure.is_some()) {
            return self;
        }
        let names: Vec<&str> = self.0.iter().map(|pass| pass.name.as_str()).collect();
        let failure = format!(
            "the composition was to run a pass {place} `{name}`, which it doesn't have; its passes are {}",
            names.join(", ")
        );
        let message = failure.clone();
        let pass = Pass::new(&format!("missing {name}"), move |_| bail!("{message}"));
        self.0.insert(
            0,
            Pass {
                failure: Some(failure),
                ..pass
            },
        );
        self
    }

    /// Fails, saying what's wrong, when the composition names a pass it doesn't have: an extraction checks it before it
    /// reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        match self.0.iter().find_map(|pass| pass.failure.as_deref()) {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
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

/// The extensions pass: keeps the `x-` extensions `patterns` names (exact names, or prefixes ending in `*`) as
/// attributes of the declarations read after it.
pub fn extensions(patterns: Vec<String>) -> Pass {
    Pass::new(PASS_EXTENSIONS, move |api| {
        api.document.keep_extensions(patterns.clone());
        Ok(())
    })
}

/// The `openapi-spec` built-in, keeping the `x-` extensions `kept` names (`inputs.extensions`): its passes, in order.
pub fn defaults(kept: &[String]) -> Passes {
    Passes(vec![
        extensions(kept.to_vec()),
        Pass::new(PASS_OPERATIONS, |api| {
            let (declarations, relationships) = operations::operations(&api.document, &api.source);
            api.declarations.extend(declarations);
            api.relationships.extend(relationships);
            Ok(())
        }),
        Pass::new(PASS_SHARED, |api| {
            let declarations = shared::shared(&api.document, &api.source);
            api.declarations.extend(declarations);
            Ok(())
        }),
        Pass::new(PASS_SCHEMAS, |api| {
            let (declarations, relationships) = schemas::schemas(&api.document, &api.source);
            api.declarations.extend(declarations);
            api.relationships.extend(relationships);
            Ok(())
        }),
        Pass::new(PASS_SECURITY, |api| {
            let declarations = security::schemes(&api.document, &api.source);
            api.declarations.extend(declarations);
            Ok(())
        }),
    ])
}
