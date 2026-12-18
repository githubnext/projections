//! The syntax tree of the type system part of GraphQL's grammar (the October 2021 specification, section 3): schema,
//! type and directive definitions and their extensions, as [`crate::parse`] reads them.

/// Where a definition is written: its file and the line it starts on.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub file: String,
    pub line: usize,
}

/// A constant value, as an argument or a default writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum ConstValue {
    Int(String),
    Float(String),
    String(String),
    Boolean(bool),
    Null,
    Enum(String),
    List(Vec<ConstValue>),
    Object(Vec<(String, ConstValue)>),
    /// A variable, which only operations use; read so a stray one doesn't stop the file.
    Variable(String),
}

/// A type where values flow: a named type, a list of one, or either non-null.
#[derive(Clone, Debug, PartialEq)]
pub enum TypeRef {
    Named(String),
    List(Box<TypeRef>),
    NonNull(Box<TypeRef>),
}

impl TypeRef {
    /// The named type at its core: `Post` of `[Post!]!`.
    pub fn named(&self) -> &str {
        match self {
            TypeRef::Named(name) => name,
            TypeRef::List(inner) | TypeRef::NonNull(inner) => inner.named(),
        }
    }

    pub fn is_non_null(&self) -> bool {
        matches!(self, TypeRef::NonNull(_))
    }
}

/// An applied directive: `@key(fields: "id")`.
#[derive(Clone, Debug, PartialEq)]
pub struct Directive {
    pub name: String,
    pub arguments: Vec<(String, ConstValue)>,
}

/// An argument of a field or directive, or a field of an input type.
#[derive(Clone, Debug, PartialEq)]
pub struct InputValue {
    pub description: Option<String>,
    pub name: String,
    pub ty: TypeRef,
    pub default: Option<ConstValue>,
    pub directives: Vec<Directive>,
    pub at: Location,
}

impl InputValue {
    /// Whether a request must give it: non-null without a default.
    pub fn is_required(&self) -> bool {
        self.ty.is_non_null() && self.default.is_none()
    }
}

/// A field of an object or interface type.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub description: Option<String>,
    pub name: String,
    pub arguments: Vec<InputValue>,
    pub ty: TypeRef,
    pub directives: Vec<Directive>,
    pub at: Location,
}

/// A value of an enum type.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumValue {
    pub description: Option<String>,
    pub name: String,
    pub directives: Vec<Directive>,
    pub at: Location,
}

/// The kind of a named type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeKind {
    Scalar,
    Object,
    Interface,
    Union,
    Enum,
    Input,
}

impl TypeKind {
    /// The keyword that declares it: `type` for an object type.
    pub fn keyword(self) -> &'static str {
        match self {
            TypeKind::Scalar => "scalar",
            TypeKind::Object => "type",
            TypeKind::Interface => "interface",
            TypeKind::Union => "union",
            TypeKind::Enum => "enum",
            TypeKind::Input => "input",
        }
    }

    /// Its name, as entities' kinds and contract terms write it: `object` for an object type.
    pub fn word(self) -> &'static str {
        match self {
            TypeKind::Object => "object",
            other => other.keyword(),
        }
    }

    pub(crate) fn of_keyword(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "scalar" => TypeKind::Scalar,
            "type" => TypeKind::Object,
            "interface" => TypeKind::Interface,
            "union" => TypeKind::Union,
            "enum" => TypeKind::Enum,
            "input" => TypeKind::Input,
            _ => return None,
        })
    }
}

/// A named type's definition or extension. Only the parts of its kind are filled: an object or interface type's
/// `interfaces` and `fields`, a union's `members`, an enum's `values` and an input type's `input_fields`.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeDefinition {
    pub kind: TypeKind,
    /// `extend type …` rather than `type …`.
    pub extend: bool,
    pub description: Option<String>,
    pub name: String,
    pub interfaces: Vec<String>,
    pub directives: Vec<Directive>,
    pub fields: Vec<Field>,
    pub input_fields: Vec<InputValue>,
    pub values: Vec<EnumValue>,
    pub members: Vec<String>,
    pub at: Location,
}

/// A schema definition or extension: its root operation types (`query: Query`) and directives.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaDefinition {
    pub extend: bool,
    pub description: Option<String>,
    pub directives: Vec<Directive>,
    /// Each root operation type, by operation (`query`, `mutation`, `subscription`), in order.
    pub roots: Vec<(String, String)>,
    pub at: Location,
}

/// A directive definition: `directive @auth(requires: Role = ADMIN) repeatable on OBJECT | FIELD_DEFINITION`.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectiveDefinition {
    pub description: Option<String>,
    pub name: String,
    pub arguments: Vec<InputValue>,
    pub repeatable: bool,
    pub locations: Vec<String>,
    pub at: Location,
}

/// One definition of a document.
#[derive(Clone, Debug, PartialEq)]
pub enum Definition {
    Schema(SchemaDefinition),
    Type(TypeDefinition),
    Directive(DirectiveDefinition),
    /// An operation or fragment, which isn't part of the schema.
    Executable(Location),
}

/// One file's definitions.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub file: String,
    pub definitions: Vec<Definition>,
}

impl Document {
    /// Whether it defines or extends part of a schema, rather than holding only operations and fragments.
    pub fn declares_schema(&self) -> bool {
        self.definitions
            .iter()
            .any(|definition| !matches!(definition, Definition::Executable(_)))
    }
}
