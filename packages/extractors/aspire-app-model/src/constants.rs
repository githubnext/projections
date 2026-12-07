//! The `const` string fields an AppHost names its resources with: those its own
//! source declares and those of the projects it references
//! (`Services.WebApi` in a shared project), each a constant string or a
//! concatenation of them. A `static readonly string` field initialized with one
//! is read the same way: nothing but a static constructor could assign it
//! again, which an AppHost's names never need.

use crate::lexer::{self, Token};
use crate::parse::{self, Expr, Item};
use std::collections::BTreeMap;

/// Constant string fields by qualified name (`Shop.Shared.Services.WebApi`), and every field declared with its file.
#[derive(Debug, Default)]
pub(crate) struct Constants {
    values: BTreeMap<String, String>,
    /// Resolved or not: a name that may be a field never resolved is no other field's.
    declared: BTreeMap<String, String>,
}

/// A `const` (or `static readonly string`) field as declared: its class's qualified name, its own name, its file and its initializer.
struct Declared {
    class: String,
    name: String,
    file: String,
    value: Expr,
}

/// Whether `class` is one `imports` (a file's `using static` classes) names.
fn imported(class: &str, imports: &[String]) -> bool {
    imports.iter().any(|import| match import.strip_prefix("global::") {
        Some(import) => class == import,
        None => class == import || class.ends_with(&format!(".{import}")),
    })
}

const TYPES: [&str; 4] = ["class", "struct", "record", "interface"];

impl Constants {
    /// The constants `sources` (file, source) declare, each resolved once every constant it names is.
    pub fn read<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut declared = Vec::new();
        let mut file_imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (file, source) in sources {
            if !may_declare(source) {
                continue;
            }
            let tokens = lexer::lex(source);
            declarations(&parse::items(&tokens), &[], file, &mut declared);
            file_imports.insert(file.to_owned(), imports(&tokens));
        }
        let mut constants = Self {
            values: BTreeMap::new(),
            declared: declared
                .iter()
                .map(|field| (format!("{}.{}", field.class, field.name), field.file.clone()))
                .collect(),
        };
        // A constant resolves once every field it may name has, so none binds to another declared later.
        loop {
            let mut resolved = false;
            for field in &declared {
                let key = format!("{}.{}", field.class, field.name);
                if constants.values.contains_key(&key) {
                    continue;
                }
                let imports = file_imports.get(&field.file).map_or(&[][..], Vec::as_slice);
                if let Some(value) = constants.value(&field.value, &field.class, imports) {
                    constants.values.insert(key, value);
                    resolved = true;
                }
            }
            if !resolved {
                return constants;
            }
        }
    }

    /// The value of the constant a qualified name (`Services.WebApi`, `Shop.Shared.Services.WebApi`, or
    /// `global::Shop.Shared.Services.WebApi`, which names only that) names: the one field whose qualified name ends
    /// with it, or several with the same value.
    pub fn qualified(&self, path: &str) -> Option<String> {
        let (path, exact) = path.strip_prefix("global::").map_or((path, false), |path| (path, true));
        let suffix = format!(".{path}");
        self.only(|key, _| key == path || (!exact && key.ends_with(&suffix)))
    }

    /// The value of the constant a simple name names in `file`: one its classes declare, or a class it imports with
    /// `using static` (`imports`) does.
    pub fn simple(&self, name: &str, file: &str, imports: &[String]) -> Option<String> {
        self.only(|key, declared| {
            let Some((class, field)) = key.rsplit_once('.') else {
                return false;
            };
            field == name && (declared == file || imported(class, imports))
        })
    }

    /// The value of the fields `matches` (qualified name, file) when there are any, each is resolved and all are the same.
    fn only(&self, matches: impl Fn(&str, &str) -> bool) -> Option<String> {
        let mut found: Option<&String> = None;
        for (key, file) in &self.declared {
            if !matches(key, file) {
                continue;
            }
            let value = self.values.get(key)?;
            if found.is_some_and(|found| found != value) {
                return None;
            }
            found = Some(value);
        }
        found.cloned()
    }

    /// An initializer's value, in `class` of a file importing `imports` with `using static`: a string, a concatenation,
    /// or a constant of the class (or one enclosing it), of an imported class, or of another class it qualifies.
    fn value(&self, expr: &Expr, class: &str, imports: &[String]) -> Option<String> {
        match expr {
            Expr::Str(value) => value.clone(),
            Expr::Concat(parts) => parts.iter().map(|part| self.value(part, class, imports)).collect(),
            Expr::Name(name) => {
                let mut scope = class;
                loop {
                    let key = format!("{scope}.{name}");
                    if self.declared.contains_key(&key) {
                        return self.values.get(&key).cloned();
                    }
                    match scope.rsplit_once('.') {
                        Some((outer, _)) => scope = outer,
                        None => {
                            return self.only(|key, _| {
                                key.rsplit_once('.')
                                    .is_some_and(|(class, field)| field == name && imported(class, imports))
                            });
                        }
                    }
                }
            }
            Expr::Member { .. } => self.qualified(&dotted(expr)?),
            _ => None,
        }
    }
}

/// Whether a source file may declare a field [`Constants::read`] reads, so that other files needn't be parsed.
pub(crate) fn may_declare(source: &str) -> bool {
    source.contains("const") || source.contains("readonly")
}

/// A qualified name as written (`Shop.Shared.Services.WebApi`), when `expr` is one.
pub(crate) fn dotted(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.clone()),
        Expr::Member { target, name } => Some(format!("{}.{name}", dotted(target)?)),
        _ => None,
    }
}

/// The classes `using static` imports in a file's tokens.
pub(crate) fn imports(tokens: &[Token]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, window) in tokens.windows(2).enumerate() {
        if window[0].keyword("using") && window[1].keyword("static") {
            let rest = &tokens[index + 2..];
            let end = rest.iter().position(|token| token.is(";")).unwrap_or(rest.len());
            // `global::A.B` stays qualified from the global namespace, as a name written so does.
            let name: String = rest[..end].iter().map(|token| token.text.as_str()).collect();
            if !name.is_empty() {
                found.push(name);
            }
        }
    }
    found
}

/// The `const` fields `items` declare in `scope` (namespaces and classes enclosing them).
fn declarations(items: &[Item], scope: &[String], file: &str, declared: &mut Vec<Declared>) {
    let mut scope = scope.to_vec();
    for item in items {
        match item {
            Item::Statement(tokens) => {
                // A file-scoped `namespace N;` holds the rest of the file.
                if tokens.first().is_some_and(|t| t.keyword("namespace")) {
                    scope.extend(tokens[1..].iter().filter_map(Token::ident).map(str::to_owned));
                } else if !scope.is_empty() {
                    fields(tokens, &scope.join("."), file, declared);
                }
            }
            Item::Block { head, body } => {
                if head.first().is_some_and(|t| t.keyword("namespace")) {
                    let mut inner = scope.clone();
                    inner.extend(head[1..].iter().filter_map(Token::ident).map(str::to_owned));
                    declarations(body, &inner, file, declared);
                } else if let Some(name) = type_name(head) {
                    let mut inner = scope.clone();
                    inner.push(name.to_owned());
                    declarations(body, &inner, file, declared);
                }
            }
        }
    }
}

/// The name a type declaration's head declares (`public static class Services`, `record class R`).
fn type_name(head: &[Token]) -> Option<&str> {
    head.windows(2).find_map(|pair| {
        let name = pair[1].ident()?;
        (TYPES.iter().any(|word| pair[0].keyword(word)) && !TYPES.contains(&name)).then_some(name)
    })
}

/// Modifiers a field declaration may start with.
const MODIFIERS: [&str; 9] = [
    "public",
    "private",
    "protected",
    "internal",
    "file",
    "new",
    "static",
    "readonly",
    "const",
];

/// The fields a `const` declaration statement in `class` declares (`const string A = "a", B = A + "b";`), or a
/// `static readonly string` one does (`static readonly string Cache = Prefix + "cache";`).
fn fields(tokens: &[Token], class: &str, file: &str, declared: &mut Vec<Declared>) {
    let at = tokens
        .iter()
        .position(|t| !MODIFIERS.iter().any(|word| t.keyword(word)))
        .unwrap_or(tokens.len());
    let modifiers = &tokens[..at];
    let has = |word: &str| modifiers.iter().any(|t| t.keyword(word));
    let declaration = &tokens[at..];
    if has("const") {
        // `const` declares a constant of any type; its value is read when it is a string.
    } else if has("static") && has("readonly") {
        // A static field's type comes first: only a string's initializer can name a resource.
        let names_string = |tokens: &[Token]| {
            let text: String = tokens.iter().map(|t| t.text.as_str()).collect();
            matches!(text.as_str(), "string" | "String" | "System.String" | "global::System.String")
        };
        let Some(equals) = parse::find(declaration, "=") else {
            return;
        };
        if equals < 2 || !names_string(&declaration[..equals - 1]) {
            return;
        }
    } else {
        return;
    }
    if declaration.iter().take_while(|t| !t.is("=")).any(|t| t.is("(")) {
        return;
    }
    for declarator in parse::split(declaration, ",") {
        let Some(equals) = parse::find(declarator, "=") else {
            continue;
        };
        let Some(name) = equals.checked_sub(1).and_then(|at| declarator[at].ident()) else {
            continue;
        };
        declared.push(Declared {
            class: class.to_owned(),
            name: name.to_owned(),
            file: file.to_owned(),
            value: parse::expression(&declarator[equals + 1..]),
        });
    }
}
