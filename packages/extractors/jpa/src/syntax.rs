//! What the parser keeps of a Java or Kotlin source file: its package and
//! imports, and its type declarations with their annotations, fields and enum
//! constants. Method bodies and expressions are skipped.

/// An annotation, such as `@Table(name = "owners")`, with its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    /// The name as written: `Entity`, `jakarta.persistence.Entity` or an import alias.
    pub name: String,
    /// A Kotlin use-site target, such as `field` in `@field:Column`.
    pub target: Option<String>,
    /// Its arguments, in order.
    pub args: Vec<Arg>,
    /// The line it is on.
    pub line: usize,
}

/// One argument of an annotation: `name = "owners"`, or the single value of `@Table("owners")`.
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    /// The argument's name; `None` for the single `value`.
    pub name: Option<String>,
    /// Its value as written.
    pub value: Expr,
}

/// An annotation argument's value, or a constant's initializer.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A string literal, unquoted and unescaped.
    Str(String),
    /// A number literal as written: `255`, `0x1F`, `10L`.
    Num(String),
    /// `true` or `false`.
    Bool(bool),
    /// A name, possibly qualified: an enum constant (`GenerationType.IDENTITY`) or a constant (`Tables.OWNERS`).
    Path(Vec<String>),
    /// A class literal: `Owner.class` or `Owner::class`.
    Class(Vec<String>),
    /// A nested annotation: `@JoinColumn(name = "owner_id")` in `joinColumns`.
    Annotation(Box<Annotation>),
    /// An array: Java's `{a, b}`, Kotlin's `[a, b]` or `arrayOf(a, b)`.
    Array(Vec<Expr>),
    /// String concatenation: `"owner" + "_id"`.
    Concat(Vec<Expr>),
    /// A Kotlin string template, `"${PREFIX}orders"`: text, and the names or other code it interpolates.
    Template(Vec<Expr>),
    /// Anything else, which no mapping reads.
    Other,
}

/// A type as written: `List<Pet>`, `byte[]`, `Int?`.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeRef {
    /// The name as written, by segment: `["java", "util", "List"]` or `["List"]`.
    pub path: Vec<String>,
    /// Its type arguments: `Pet` in `List<Pet>`.
    pub args: Vec<TypeRef>,
    /// Java array dimensions.
    pub array: usize,
    /// Kotlin's `?`.
    pub nullable: bool,
}

impl TypeRef {
    /// The type's simple name: `Pet` for `com.example.Pet`.
    pub fn simple(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }

    /// The type as written, without Kotlin's `?`.
    pub fn display(&self) -> String {
        let mut text = self.path.join(".");
        if !self.args.is_empty() {
            let args: Vec<String> = self.args.iter().map(TypeRef::display).collect();
            text.push_str(&format!("<{}>", args.join(", ")));
        }
        for _ in 0..self.array {
            text.push_str("[]");
        }
        text
    }
}

/// A field: a Java field, or a Kotlin property with a backing field (one in the
/// class body, or a `val` or `var` constructor parameter).
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// The field's or property's name.
    pub name: String,
    /// `None` for a Kotlin property whose type is inferred from an initializer the parser couldn't read.
    pub ty: Option<TypeRef>,
    /// Its annotations, in order.
    pub annotations: Vec<Annotation>,
    /// Its modifiers as written: `static`, `final`, `transient`, `private`, Kotlin's `const` or `lateinit`.
    pub modifiers: Vec<String>,
    /// A constant's initializer, when it is a literal, a name or a concatenation of them.
    pub value: Option<Expr>,
    /// A Kotlin primary constructor's `val` or `var` parameter.
    pub parameter: bool,
    /// The line it is declared on.
    pub line: usize,
}

impl Field {
    /// Whether it is declared with `modifier`.
    pub fn has_modifier(&self, modifier: &str) -> bool {
        self.modifiers.iter().any(|m| m == modifier)
    }
}

/// What kind of type a declaration declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Class,
    Interface,
    Enum,
    Record,
    AnnotationType,
    /// A Kotlin `object` or `companion object`.
    Object,
}

/// A class, interface, enum, record or Kotlin object, and the types nested in it.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeDecl {
    /// What kind of type it is.
    pub kind: Kind,
    /// Its simple name.
    pub name: String,
    /// Its annotations, in order.
    pub annotations: Vec<Annotation>,
    /// Its modifiers as written: `abstract`, `public`, Kotlin's `data` or `open`.
    pub modifiers: Vec<String>,
    /// Java's `extends` and Kotlin's supertypes, in order; Kotlin marks those it constructs (`Base()`).
    pub supertypes: Vec<(TypeRef, bool)>,
    /// Its fields, and a Kotlin class's properties, in order.
    pub fields: Vec<Field>,
    /// An enum's constants, in order.
    pub constants: Vec<String>,
    /// The types declared inside it.
    pub nested: Vec<TypeDecl>,
    /// The line it is declared on.
    pub line: usize,
}

impl TypeDecl {
    /// A declaration of `kind` named `name` at `line`, with nothing in it yet.
    pub fn new(kind: Kind, name: String, line: usize) -> Self {
        TypeDecl {
            kind,
            name,
            annotations: Vec::new(),
            modifiers: Vec::new(),
            supertypes: Vec::new(),
            fields: Vec::new(),
            constants: Vec::new(),
            nested: Vec::new(),
            line,
        }
    }
}

/// An `import`.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    /// The imported name: `jakarta.persistence.Entity`, or the package of `jakarta.persistence.*`.
    pub path: String,
    /// Whether it imports every name of a package (`.*`).
    pub wildcard: bool,
    /// Kotlin's `import … as Alias`.
    pub alias: Option<String>,
}

/// A parsed source file.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Its package: `com.example.clinic`, or empty for the default package.
    pub package: String,
    /// Its imports, in order.
    pub imports: Vec<Import>,
    /// Its top-level type declarations, in order.
    pub types: Vec<TypeDecl>,
    /// Kotlin's top-level properties, such as `const val` constants.
    pub properties: Vec<Field>,
    /// Whether it is Kotlin rather than Java.
    pub kotlin: bool,
}
