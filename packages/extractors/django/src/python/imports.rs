//! What a module's imports bind.

use super::lex::{Kind, Token};
use std::collections::BTreeMap;

fn dotted_name(tokens: &[Token]) -> (String, usize) {
    let mut name = String::new();
    let mut used = 0;
    for token in tokens {
        match (&token.kind, token.text.as_str()) {
            (Kind::Name, word) if word != "as" && word != "import" && (name.is_empty() || name.ends_with('.')) => name.push_str(word),
            (Kind::Op, ".") => name.push('.'),
            (Kind::Op, "...") => name.push_str("..."),
            _ => break,
        }
        used += 1;
    }
    (name, used)
}

pub(super) fn imports(tokens: &[Token], bound: &mut BTreeMap<String, String>) {
    for part in tokens.split(|t| t.kind == Kind::Op && t.text == ",") {
        let (name, used) = dotted_name(part);
        if name.is_empty() {
            continue;
        }
        match part.get(used..) {
            Some([as_keyword, alias, ..]) if as_keyword.text == "as" => {
                bound.insert(alias.text.clone(), name);
            }
            _ => {
                let first = name.split('.').next().unwrap_or(&name).to_owned();
                bound.insert(first.clone(), first);
            }
        }
    }
}

pub(super) fn from_imports(tokens: &[Token], package: &str, bound: &mut BTreeMap<String, String>) {
    let (module, used) = dotted_name(tokens);
    let dots = module.chars().take_while(|c| *c == '.').count();
    let module = if dots > 0 {
        let mut parts: Vec<&str> = package.split('.').filter(|p| !p.is_empty()).collect();
        for _ in 1..dots {
            parts.pop();
        }
        let rest = &module[dots..];
        if !rest.is_empty() {
            parts.push(rest);
        }
        parts.join(".")
    } else {
        module
    };
    let Some(rest) = tokens.get(used + 1..) else { return };
    let names: Vec<&Token> = rest
        .iter()
        .filter(|t| !(t.kind == Kind::Op && matches!(t.text.as_str(), "(" | ")" | ",")))
        .collect();
    let mut i = 0;
    while i < names.len() {
        let token = names[i];
        if token.kind == Kind::Name {
            let target = if module.is_empty() {
                token.text.clone()
            } else {
                format!("{module}.{}", token.text)
            };
            if names.get(i + 1).is_some_and(|t| t.text == "as") && names.get(i + 2).is_some() {
                bound.insert(names[i + 2].text.clone(), target);
                i += 3;
                continue;
            }
            bound.insert(token.text.clone(), target);
        }
        i += 1;
    }
}
