//! A file's `import` declarations, and its calls to the methods that configure a NestJS application.

use super::{Call, Import, call_arguments};
use crate::lexer::{Kind, Token};
use crate::syntax::{skip_angles, written};

/// The methods whose calls [`calls`] records: `NestFactory.create`, `app.setGlobalPrefix`, `app.enableVersioning` and
/// `RouterModule.register`.
pub const CALLS: [&str; 4] = ["create", "setGlobalPrefix", "enableVersioning", "register"];

/// The names each `import … from '…'` binds; side-effect imports, dynamic imports and `import x = require()` bind
/// none.
pub fn imports(tokens: &[Token]) -> Vec<Import> {
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let member = at > 0 && tokens[at - 1].is(".");
        if !token.is_word("import") || member {
            continue;
        }
        let Some(from) = tokens[at + 1..]
            .iter()
            .position(|token| token.is_word("from") || token.is(";") || token.kind == Kind::Str)
            .map(|offset| at + 1 + offset)
        else {
            continue;
        };
        let source = match tokens.get(from + 1) {
            Some(source) if tokens[from].is_word("from") && source.kind == Kind::Str => source.value.clone().unwrap_or_default(),
            _ => continue,
        };
        found.extend(clause(&tokens[at + 1..from], &source));
    }
    found
}

/// The names an import clause (`Nest, { Get, Post as P, type X }`, `* as common`) binds from `source`.
fn clause(tokens: &[Token], source: &str) -> Vec<Import> {
    let bind = |local: &Token, imported: &str| Import {
        local: local.text.clone(),
        imported: imported.to_owned(),
        source: source.to_owned(),
    };
    let tokens = match tokens {
        [kind, rest @ ..] if kind.is_word("type") && rest.first().is_some_and(|next| !next.is(",")) => rest,
        tokens => tokens,
    };
    let mut found = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        match &tokens[at..] {
            [star, alias, local, ..] if star.is("*") && alias.is_word("as") => {
                found.push(bind(local, "*"));
                at += 3;
            }
            [open, ..] if open.is("{") => {
                let close = tokens.iter().position(|token| token.is("}")).unwrap_or(tokens.len());
                found.extend(
                    named(&tokens[at + 1..close])
                        .into_iter()
                        .map(|(local, imported)| bind(local, &imported)),
                );
                at = close + 1;
            }
            [local, ..] if local.kind == Kind::Ident => {
                found.push(bind(local, "default"));
                at += 1;
            }
            _ => at += 1,
        }
    }
    found
}

/// The `{ … }` of an import: each binding's local name and the name it imports.
fn named(tokens: &[Token]) -> Vec<(&Token, String)> {
    crate::syntax::split(tokens, false)
        .into_iter()
        .filter_map(|part| {
            let part = match part {
                [kind, rest @ ..] if kind.is_word("type") && !rest.is_empty() => rest,
                part => part,
            };
            let imported = |token: &Token| token.value.clone().unwrap_or_else(|| token.text.clone());
            match part {
                [name] => Some((name, imported(name))),
                [name, alias, local] if alias.is_word("as") => Some((local, imported(name))),
                _ => None,
            }
        })
        .collect()
}

/// Each call of a method [`CALLS`] names, through a member (`app.setGlobalPrefix(…)`), with its receiver's names.
pub fn calls(tokens: &[Token]) -> Vec<Call> {
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Ident || !CALLS.contains(&token.text.as_str()) || at < 2 {
            continue;
        }
        if !(tokens[at - 1].is(".") || tokens[at - 1].is("?.")) {
            continue;
        }
        let Some((arguments, end)) = call_arguments(tokens, skip_angles(tokens, at + 1)) else {
            continue;
        };
        let mut start = at;
        let mut names = vec![token.text.as_str()];
        while start >= 2 && (tokens[start - 1].is(".") || tokens[start - 1].is("?.")) && tokens[start - 2].kind == Kind::Ident {
            start -= 2;
            names.push(&tokens[start].text);
        }
        names.reverse();
        found.push(Call {
            callee: names.join("."),
            arguments,
            text: written(&tokens[start..end]),
            line: token.line,
        });
    }
    found
}
