//! The `const` string fields an AppHost names its resources with: those its own
//! source declares and those of the projects it references
//! (`Services.WebApi` in a shared project), each a constant string or a
//! concatenation of them. A `static readonly string` field initialized with one
//! is read the same way: nothing but a static constructor could assign it
//! again, which an AppHost's names never need.

use crate::lexer::{self, Token};
use crate::parse::{self, Expr};
use declarations::{Declared, declarations};

mod declarations;
use std::collections::BTreeMap;

/// Constant string fields by qualified name (`Shop.Shared.Services.WebApi`), and every field declared with its file.
#[derive(Debug, Default)]
pub(crate) struct Constants {
    values: BTreeMap<String, String>,
    /// Resolved or not: a name that may be a field never resolved is no other field's.
    declared: BTreeMap<String, String>,
    /// The `static readonly` fields, by qualified name: their file and position in it, which C# initializes in.
    readonly: BTreeMap<String, (String, usize)>,
}

/// Whether `class` is one `imports` (a file's `using static` classes) names.
fn imported(class: &str, imports: &[String]) -> bool {
    imports.iter().any(|import| match import.strip_prefix("global::") {
        Some(import) => class == import,
        None => class == import || class.ends_with(&format!(".{import}")),
    })
}

impl Constants {
    /// The constants `sources` (file, source) declare, each resolved once every constant it names is.
    #[cfg(test)]
    pub fn read<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self::read_with(sources, |_| None)
    }

    /// The constants `sources` declare, each file's `#if` branches decided by the symbols `symbols` gives for it (its
    /// project's), or every branch read when it gives none.
    pub fn read_with<'a, 's>(
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
        symbols: impl Fn(&str) -> Option<&'s lexer::Symbols>,
    ) -> Self {
        let mut declared = Vec::new();
        let mut file_imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (file, source) in sources {
            if !may_declare(source) {
                continue;
            }
            let tokens = match symbols(file) {
                Some(symbols) => lexer::lex_with(source, symbols).tokens,
                None => lexer::lex(source),
            };
            declarations(&parse::items(&tokens), &[], file, &mut declared);
            file_imports.insert(file.to_owned(), imports(&tokens));
        }
        let mut constants = Self {
            values: BTreeMap::new(),
            declared: declared
                .iter()
                .map(|field| (format!("{}.{}", field.class, field.name), field.file.clone()))
                .collect(),
            readonly: declared
                .iter()
                .filter_map(|field| Some((format!("{}.{}", field.class, field.name), (field.file.clone(), field.readonly?))))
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
                if let Some(value) = constants.value(&field.value, field, imports) {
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
    fn value(&self, expr: &Expr, field: &Declared, imports: &[String]) -> Option<String> {
        let class = field.class.as_str();
        match expr {
            Expr::Str(value) => value.clone(),
            Expr::Concat(parts) => parts.iter().map(|part| self.value(part, field, imports)).collect(),
            Expr::Name(name) => {
                let mut scope = class;
                loop {
                    let key = format!("{scope}.{name}");
                    if self.declared.contains_key(&key) {
                        if self.uninitialized(&key, field) {
                            return None;
                        }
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
            Expr::Member { .. } => {
                let path = dotted(expr)?;
                // `Names.Prefix` in `Names` is the class's own field, read in its initialization order too.
                let own = path
                    .rsplit_once('.')
                    .filter(|(owner, _)| class == *owner || class.ends_with(&format!(".{owner}")))
                    .map(|(_, name)| format!("{class}.{name}"));
                if own.is_some_and(|key| self.uninitialized(&key, field)) {
                    return None;
                }
                self.qualified(&path)
            }
            _ => None,
        }
    }

    /// Whether a `static readonly` field's initializer reads `key` before C# has initialized it: another
    /// `static readonly` field of its class declared at or after it, or in another file of a partial class, whose
    /// order isn't defined. It reads null there, not the value the field is declared with.
    fn uninitialized(&self, key: &str, field: &Declared) -> bool {
        let (Some(position), Some((file, other))) = (field.readonly, self.readonly.get(key)) else {
            return false;
        };
        key.rsplit_once('.').is_some_and(|(class, _)| class == field.class) && (*file != field.file || *other >= position)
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
