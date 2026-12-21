//! What stages share ([`Api`]): the document, the declarations read from it and the relationships between them; the
//! stages themselves ([`Stage`], [`Pipeline`]), a factory for each, and [`defaults`], the `openapi-spec` built-in.

use crate::Options;
use crate::document::Document;
use projections_extractor_sdk::pipeline;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Keeps the `x-` extensions `inputs.extensions` names as attributes: sugar over [`Document::keep_extensions`], so it
/// runs before the stages that read declarations.
pub const STAGE_EXTENSIONS: &str = "openapi-spec/extensions";
/// Reads each operation and webhook, and the members it declares in place.
pub const STAGE_OPERATIONS: &str = "openapi-spec/operations";
/// Reads each shared parameter, request body and response.
pub const STAGE_SHARED: &str = "openapi-spec/shared";
/// Reads each named schema, its properties and an enum's values.
pub const STAGE_SCHEMAS: &str = "openapi-spec/schemas";
/// Reads each security scheme.
pub const STAGE_SECURITY: &str = "openapi-spec/security";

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

/// What stages share: the document, the declarations they read (in the order they read them) and the relationships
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

/// The family of [`Api`]s, whatever document they borrow.
pub enum Apis {}

impl pipeline::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Apis>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Apis>;

/// The extensions stage ([`STAGE_EXTENSIONS`]): keeps the `x-` extensions `patterns` names (exact names, or prefixes
/// ending in `*`), [`Options::extensions`], as attributes of the declarations read after it.
pub fn extensions(patterns: Vec<String>) -> Stage {
    Stage::new(STAGE_EXTENSIONS, move |api| {
        crate::options::check_extensions(&patterns)?;
        api.document.keep_extensions(patterns.clone());
        Ok(())
    })
}

/// The operations stage ([`STAGE_OPERATIONS`]): each operation and webhook, and the members it declares in place.
pub fn operations() -> Stage {
    Stage::new(STAGE_OPERATIONS, |api| {
        let (declarations, relationships) = crate::operations::operations(&api.document, &api.source);
        api.declarations.extend(declarations);
        api.relationships.extend(relationships);
        Ok(())
    })
}

/// The shared stage ([`STAGE_SHARED`]): each shared parameter, request body and response.
pub fn shared() -> Stage {
    Stage::new(STAGE_SHARED, |api| {
        let declarations = crate::shared::shared(&api.document, &api.source);
        api.declarations.extend(declarations);
        Ok(())
    })
}

/// The schemas stage ([`STAGE_SCHEMAS`]): each named schema, its properties and an enum's values.
pub fn schemas() -> Stage {
    Stage::new(STAGE_SCHEMAS, |api| {
        let (declarations, relationships) = crate::schemas::schemas(&api.document, &api.source);
        api.declarations.extend(declarations);
        api.relationships.extend(relationships);
        Ok(())
    })
}

/// The security stage ([`STAGE_SECURITY`]): each security scheme.
pub fn security() -> Stage {
    Stage::new(STAGE_SECURITY, |api| {
        let declarations = crate::security::schemes(&api.document, &api.source);
        api.declarations.extend(declarations);
        Ok(())
    })
}

/// The `openapi-spec` built-in: its stages, in order, each given its part of `options` (the extensions stage, the
/// `x-` extensions to keep).
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        extensions(options.extensions.clone()),
        operations(),
        shared(),
        schemas(),
        security(),
    ])
}
