//! The `const` and `static readonly string` fields a C# file declares, in the namespaces and classes enclosing them.

use crate::lexer::Token;
use crate::parse::{self, Expr, Item};

/// A `const` (or `static readonly string`) field as declared: its class's qualified name, its own name, its file, its
/// initializer, and, for a `static readonly` one, its position among its file's fields.
pub(super) struct Declared {
    pub class: String,
    pub name: String,
    pub file: String,
    pub value: Expr,
    pub readonly: Option<usize>,
}

const TYPES: [&str; 4] = ["class", "struct", "record", "interface"];

/// The `const` fields `items` declare in `scope` (namespaces and classes enclosing them).
pub(super) fn declarations(items: &[Item], scope: &[String], file: &str, declared: &mut Vec<Declared>) {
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
    // Attribute lists (`[Obsolete]`) before the modifiers.
    let mut tokens = tokens;
    while tokens.first().is_some_and(|t| t.is("[")) {
        let Some(close) = parse::closing(tokens, 0) else {
            return;
        };
        tokens = &tokens[close + 1..];
    }
    let at = tokens
        .iter()
        .position(|t| !MODIFIERS.iter().any(|word| t.keyword(word)))
        .unwrap_or(tokens.len());
    let modifiers = &tokens[..at];
    let has = |word: &str| modifiers.iter().any(|t| t.keyword(word));
    let declaration = &tokens[at..];
    let readonly = if has("const") {
        // `const` declares a constant of any type; its value is read when it is a string.
        false
    } else if has("static") && has("readonly") {
        // A static field's type comes before the first declarator's name (`string Unused, Cache = "cache"`): only a
        // string's initializer can name a resource.
        let first = parse::split(declaration, ",").into_iter().next().unwrap_or_default();
        let name_at = parse::find(first, "=").unwrap_or(first.len());
        let text: String = first[..name_at.saturating_sub(1)].iter().map(|t| t.text.as_str()).collect();
        if !matches!(text.as_str(), "string" | "String" | "System.String" | "global::System.String") {
            return;
        }
        true
    } else {
        return;
    };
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
            readonly: readonly.then(|| declared.iter().filter(|field| field.file == file).count()),
        });
    }
}
