//! What a file declares a name as (`declarations`): each parameter, field, property or local named so, by its type, or
//! by its value when its type is inferred (`var`). A read's receiver is the configuration only if every one of them
//! says so, since which declaration a read in another method uses isn't known here.

/// The type of a local whose type comes from its value (`var config = …`).
const INFERRED: &str = "var";
/// C# statements that take an expression: a name after one is used (`return config;`), not declared.
const EXPRESSION_STATEMENTS: [&str; 3] = ["return", "throw", "await"];
/// What ends a declared name: the next parameter, the parameter list, the statement, its value, or a property's body.
const DECLARATION_ENDS: [char; 5] = [',', ')', ';', '=', '{'];
/// What may follow a declared type before its name: the nullable mark (`IConfiguration? configuration`).
const NULLABLE: char = '?';

/// One declaration of a name.
#[derive(Debug, PartialEq)]
pub(super) enum Declaration<'a> {
    /// Declared with a type, by its last segment (`IConfiguration` for `Microsoft.Extensions.Configuration.IConfiguration`).
    Typed(&'a str),
    /// A `var` local, by where its value ends.
    Inferred(usize),
}

/// Every declaration of `name` in `code`.
pub(super) fn declarations<'a>(code: &'a str, name: &str) -> Vec<Declaration<'a>> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices(name) {
        let after = code[at + name.len()..].trim_start();
        let whole = !code[at + name.len()..].chars().next().is_some_and(is_name_character)
            && !code[..at].chars().next_back().is_some_and(is_name_character);
        let ends = after.starts_with(DECLARATION_ENDS) && !after.starts_with("==") && !after.starts_with("=>");
        if !whole || !ends {
            continue;
        }
        let Some(r#type) = type_before(&code[..at]) else {
            continue;
        };
        if EXPRESSION_STATEMENTS.contains(&r#type) {
            continue;
        }
        if r#type != INFERRED {
            found.push(Declaration::Typed(r#type));
        } else if let Some(value) = after.strip_prefix('=') {
            let start = code.len() - value.len();
            if let Some(close) = code[start..].find(';') {
                found.push(Declaration::Inferred(start + close));
            }
        }
    }
    found
}

/// The type that `before` (the text before a name) ends with, by its last segment: `IDictionary` for
/// `IDictionary<string, string>`, `string` for `string[]`, none when it ends with no type (`= `, `(`, `,`).
fn type_before(before: &str) -> Option<&str> {
    let text = before.trim_end();
    let text = text.strip_suffix(NULLABLE).unwrap_or(text).trim_end();
    let text = match text.chars().next_back() {
        Some('>') => &text[..matching(text, '<', '>')?],
        Some(']') => &text[..matching(text, '[', ']')?],
        _ => text,
    }
    .trim_end();
    let start = text
        .char_indices()
        .rev()
        .find(|(_, character)| !(is_name_character(*character) || *character == '.'))
        .map_or(0, |(index, character)| index + character.len_utf8());
    let segment = text[start..].rsplit('.').next().unwrap_or_default();
    (!segment.is_empty()).then_some(segment)
}

/// Where the `open` that the `close` ending `text` closes is.
fn matching(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in text.char_indices().rev() {
        if character == close {
            depth += 1;
        } else if character == open {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

fn is_name_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_are_read_by_type_and_uses_are_not_declarations() {
        let code = "void A(IConfiguration config, int n) {} void B(IDictionary<string, string> config) {} \
                    private Microsoft.Extensions.Configuration.IConfigurationRoot? config; string[] config = x; \
                    public IConfiguration config { get; } var config = Build(); \
                    void C() { return config; foo(config); x = config; if (config == y) {} (IConfiguration)config; }";
        let found = declarations(code, "config");
        let at = code.find("Build();").unwrap() + "Build()".len();
        assert_eq!(
            found,
            [
                Declaration::Typed("IConfiguration"),
                Declaration::Typed("IDictionary"),
                Declaration::Typed("IConfigurationRoot"),
                Declaration::Typed("string"),
                Declaration::Typed("IConfiguration"),
                Declaration::Inferred(at),
            ]
        );
        // A longer name that contains it isn't it.
        assert_eq!(declarations("IConfiguration configs;", "config"), []);
    }
}
