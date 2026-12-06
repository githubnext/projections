//! The `const` string fields an AppHost names its resources with: those its own
//! source declares and those of the projects it references
//! (`Services.WebApi` in a shared project), each a constant string or a
//! concatenation of them.

use crate::lexer::{self, Token};
use crate::parse::{self, Expr, Item};
use std::collections::BTreeMap;

/// Constant string fields by qualified name (`Shop.Shared.Services.WebApi`), with the file declaring each.
#[derive(Debug, Default)]
pub(crate) struct Constants {
    values: BTreeMap<String, (String, String)>,
}

/// A `const` field as declared: its class's qualified name, its own name, its file and its initializer.
struct Declared {
    class: String,
    name: String,
    file: String,
    value: Expr,
}

const TYPES: [&str; 4] = ["class", "struct", "record", "interface"];

impl Constants {
    /// The constants `sources` (file, source) declare, each resolved once every constant it names is.
    pub fn read<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut declared = Vec::new();
        for (file, source) in sources {
            if !source.contains("const") {
                continue;
            }
            let tokens = lexer::lex(source);
            declarations(&parse::items(&tokens), &[], file, &mut declared);
        }
        let mut constants = Self::default();
        loop {
            let mut resolved = false;
            for field in &declared {
                let key = format!("{}.{}", field.class, field.name);
                if constants.values.contains_key(&key) {
                    continue;
                }
                if let Some(value) = constants.value(&field.value, &field.class) {
                    constants.values.insert(key, (value, field.file.clone()));
                    resolved = true;
                }
            }
            if !resolved {
                return constants;
            }
        }
    }

    /// The value of the constant a qualified name (`Services.WebApi`, `Shop.Shared.Services.WebApi`) names: the one
    /// constant whose qualified name ends with it, or several with the same value.
    pub fn qualified(&self, path: &str) -> Option<String> {
        let suffix = format!(".{path}");
        one(self
            .values
            .iter()
            .filter(|(key, _)| *key == path || key.ends_with(&suffix))
            .map(|(_, (value, _))| value))
    }

    /// The value of the constant a simple name names in `file`: one its classes declare, or a class it imports with
    /// `using static` (`imports`) does.
    pub fn simple(&self, name: &str, file: &str, imports: &[String]) -> Option<String> {
        one(self
            .values
            .iter()
            .filter(|(key, (_, declared))| {
                let Some((class, field)) = key.rsplit_once('.') else {
                    return false;
                };
                field == name
                    && (declared == file
                        || imports
                            .iter()
                            .any(|import| class == import || class.ends_with(&format!(".{import}"))))
            })
            .map(|(_, (value, _))| value))
    }

    /// An initializer's value, in `class`: a string, a concatenation, or a constant of the class (or one enclosing it)
    /// or another.
    fn value(&self, expr: &Expr, class: &str) -> Option<String> {
        match expr {
            Expr::Str(value) => value.clone(),
            Expr::Concat(parts) => parts.iter().map(|part| self.value(part, class)).collect(),
            Expr::Name(name) => {
                let mut scope = class;
                loop {
                    if let Some((value, _)) = self.values.get(&format!("{scope}.{name}")) {
                        return Some(value.clone());
                    }
                    scope = scope.rsplit_once('.')?.0;
                }
            }
            Expr::Member { .. } => self.qualified(&dotted(expr)?),
            _ => None,
        }
    }
}

/// The value all of `values` are, when there are any.
fn one<'a>(mut values: impl Iterator<Item = &'a String>) -> Option<String> {
    let first = values.next()?;
    values.all(|value| value == first).then(|| first.clone())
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
            let name: String = rest[..end]
                .iter()
                .filter(|token| !(token.keyword("global") || token.is("::")))
                .map(|token| token.text.as_str())
                .collect();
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

/// The fields a `const` declaration statement in `class` declares: `const string A = "a", B = A + "b";`.
fn fields(tokens: &[Token], class: &str, file: &str, declared: &mut Vec<Declared>) {
    let Some(at) = tokens.iter().position(|t| t.keyword("const")) else {
        return;
    };
    if tokens[..at].iter().any(|t| t.is("(") || t.is("=")) {
        return;
    }
    for declarator in parse::split(&tokens[at + 1..], ",") {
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
