//! Whether a Go file registers models, read as the Go SDK's `goorm` package reads its registrations
//! (`goorm.RegistersModels`): `projections explore` proposes `go-orm-schema` only where some file does, without running
//! Go. The calls that register models are xorm's `RegisterModel`, `Sync` and `Sync2`, and GORM's `AutoMigrate`, called
//! on anything, naming a model as `new(T)`, `&T{}` or `T{}`; a `RegisterModel` call naming none (a slice or a variable)
//! still keeps the application's list. A function's declared name and an interface's or type's methods aren't calls.

use crate::lex::{Kind, Token, tokens};

/// The calls that register models.
const REGISTRATIONS: [&str; 4] = ["RegisterModel", "Sync", "Sync2", "AutoMigrate"];

/// The registration call that keeps the application's list of xorm models, which registers whether or not it names
/// one.
const REGISTRY: &str = "RegisterModel";

/// Whether Go `source` registers a model with xorm or GORM.
pub fn registers_models(source: &str) -> bool {
    let tokens: Vec<Token> = tokens(source);
    let mut at = 0;
    while at < tokens.len() {
        match tokens[at].ident() {
            Some("import") => at = imports(&tokens, at + 1),
            Some("type") => at = types(&tokens, at + 1),
            // An interface type's methods are declared, not called.
            Some("interface") if tokens.get(at + 1).is_some_and(|next| next.is('{')) => at = closing(&tokens, at + 1),
            Some("func") => at = declared_name(&tokens, at + 1),
            Some(name) if is_call(&tokens, at) && REGISTRATIONS.contains(&name) => {
                if name == REGISTRY || registers(&tokens, at + 2) {
                    return true;
                }
                at += 1;
            }
            _ => at += 1,
        }
    }
    false
}

/// The index after a function declaration's name, from the token after `func` at `at` (past a method's receiver), so
/// the name declared (a `RegisterModel` wrapper's own) isn't read as a call; `at` itself for a function literal.
fn declared_name(tokens: &[Token], at: usize) -> usize {
    let name = if tokens.get(at).is_some_and(|token| token.is('(')) {
        closing(tokens, at)
    } else {
        at
    };
    match tokens.get(name) {
        Some(token) if token.ident().is_some() && is_call(tokens, name) => name + 1,
        _ => at,
    }
}

/// Whether the identifier at `at` is called: an opening parenthesis follows it.
fn is_call(tokens: &[Token], at: usize) -> bool {
    tokens.get(at + 1).is_some_and(|token| token.is('('))
}

/// The index after the token closing the group that opens at `at` (`(`, `[` or `{`).
fn closing(tokens: &[Token], at: usize) -> usize {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(at) {
        match token.kind {
            Kind::Punct('(' | '[' | '{') => depth += 1,
            Kind::Punct(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// The index after an import declaration starting at `at`, single or grouped.
fn imports(tokens: &[Token], at: usize) -> usize {
    let spec = |at: usize| -> usize {
        let at = match tokens.get(at).map(|token| &token.kind) {
            Some(Kind::Ident(_) | Kind::Punct('.' | '_')) => at + 1,
            _ => at,
        };
        at + 1
    };
    if tokens.get(at).is_some_and(|token| token.is('(')) {
        let end = closing(tokens, at);
        let mut index = at + 1;
        while index < end.saturating_sub(1) {
            if tokens[index].kind == Kind::Newline || tokens[index].is(';') {
                index += 1;
            } else {
                index = spec(index);
            }
        }
        end
    } else {
        spec(at)
    }
}

/// The index after a type declaration starting at `at`, single or grouped.
fn types(tokens: &[Token], at: usize) -> usize {
    if tokens.get(at).is_some_and(|token| token.is('(')) {
        let end = closing(tokens, at);
        let mut index = at + 1;
        while index < end.saturating_sub(1) {
            if tokens[index].ident().is_some() {
                index = spec_type(tokens, index);
            } else {
                index += 1;
            }
        }
        return end;
    }
    spec_type(tokens, at)
}

/// The index after one type spec at `at`: a struct's body, or any other type to the end of its line, past any braces
/// it opens.
fn spec_type(tokens: &[Token], at: usize) -> usize {
    if tokens.get(at).and_then(Token::ident).is_none() {
        return at + 1;
    }
    if tokens.get(at + 1).is_some_and(|token| token.is_ident("struct")) && tokens.get(at + 2).is_some_and(|token| token.is('{')) {
        return closing(tokens, at + 2);
    }
    let mut index = at + 1;
    while index < tokens.len() && tokens[index].kind != Kind::Newline {
        index = if matches!(tokens[index].kind, Kind::Punct('(' | '[' | '{')) {
            closing(tokens, index)
        } else {
            index + 1
        };
    }
    index
}

/// Whether a registration call's arguments (from `at`, after its `(`) name a model: `new(T)`, `&T{…}` or `T{…}`, each
/// optionally `pkg.T`.
fn registers(tokens: &[Token], at: usize) -> bool {
    let end = closing(tokens, at - 1).saturating_sub(1);
    (at..end).any(|index| {
        let token = &tokens[index];
        let (named, literal) = if token.is_ident("new") && tokens.get(index + 1).is_some_and(|next| next.is('(')) {
            (qualified(tokens, index + 2), false)
        } else if token.is('&') {
            (qualified(tokens, index + 1), true)
        } else if token.ident().is_some() && starts_argument(tokens, index, at) {
            (qualified(tokens, index), true)
        } else {
            (None, false)
        };
        named.is_some_and(|after| !literal || tokens.get(after).is_some_and(|next| next.is('{')))
    })
}

/// Whether the token at `index` starts one of a call's arguments (the first at `first`): right after `(` or `,`.
fn starts_argument(tokens: &[Token], index: usize, first: usize) -> bool {
    let previous = tokens[first..index].iter().rev().find(|token| token.kind != Kind::Newline);
    previous.is_none_or(|token| token.is(','))
}

/// The index after a type name at `at`, `T` or `pkg.T`, when there is one.
fn qualified(tokens: &[Token], at: usize) -> Option<usize> {
    tokens.get(at)?.ident()?;
    if tokens.get(at + 1).is_some_and(|token| token.is('.')) {
        tokens.get(at + 2)?.ident()?;
        return Some(at + 3);
    }
    Some(at + 1)
}

#[cfg(test)]
mod tests {
    use super::registers_models;

    #[test]
    fn declarations_of_register_model_are_not_calls() {
        assert!(!registers_models(
            "package main\n\nvar registry interface {\n\tRegisterModel(beans ...any)\n}\n\nfunc RegisterModel(beans ...any) {}\n\nfunc (r *Registry) RegisterModel(beans ...any) {}\n"
        ));
        assert!(!registers_models(
            "package main\n\ntype Registry interface { RegisterModel(beans ...any) }\n"
        ));
        // A call naming no model still keeps the list; a Sync naming none doesn't register.
        assert!(registers_models("package main\n\nfunc init() { RegisterModel(models...) }\n"));
        assert!(!registers_models("package main\n\nfunc flush(f *os.File) { f.Sync() }\n"));
    }

    #[test]
    fn bare_literals_register_and_nested_ones_do_not() {
        assert!(registers_models("package main\nfunc migrate() {\n\tdb.AutoMigrate(User{})\n}\n"));
        assert!(registers_models("package main\nfunc migrate() {\n\tx.Sync2(new(models.User))\n}\n"));
        assert!(!registers_models("package main\nfunc migrate() {\n\tdb.AutoMigrate(users...)\n}\n"));
        assert!(!registers_models(
            "package main\nfunc migrate() {\n\tdb.AutoMigrate(f(User{}))\n}\n"
        ));
    }
}
