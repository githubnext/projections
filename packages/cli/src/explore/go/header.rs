//! A Go source file's header, as the Go parser reads it: its package clause, then its import declarations, before any
//! other declaration. [`imports`] reads the import paths from it, by tokens rather than by lines, so comments, raw
//! string literals, semicolons and line breaks are where Go allows them.

/// A token of a Go source's header: a name, a string literal's value, or one character of punctuation.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Name(String),
    Text(String),
    Punctuation(char),
}

/// The tokens of a Go source, comments and white space left out, read only as far as they are asked for.
struct Tokens<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str) -> Self {
        // Go accepts a byte order mark at the start of a file.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Self {
            rest: text.chars().peekable(),
        }
    }

    /// The characters of an interpreted string literal, after its opening quote, up to its closing one, each escape
    /// decoded ([`Self::escape`]).
    fn interpreted(&mut self) -> String {
        let mut value = String::new();
        while let Some(character) = self.rest.next() {
            match character {
                '"' | '\n' => break,
                '\\' => value.extend(self.escape()),
                _ => value.push(character),
            }
        }
        value
    }

    /// The character the escape after a backslash stands for, as Go decodes it: a one-character escape (`\n`, `\"`),
    /// three octal digits, `\x` and two hexadecimal digits, `\u` and four, or `\U` and eight. `None` for an invalid
    /// one, whose characters are dropped.
    fn escape(&mut self) -> Option<char> {
        let digits = |tokens: &mut Self, count: usize, radix: u32, first: Option<char>| {
            let text: String = first
                .into_iter()
                .chain((0..count - usize::from(first.is_some())).filter_map(|_| tokens.rest.next()))
                .collect();
            u32::from_str_radix(&text, radix).ok().and_then(char::from_u32)
        };
        match self.rest.next()? {
            'a' => Some('\u{7}'),
            'b' => Some('\u{8}'),
            'f' => Some('\u{c}'),
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            'v' => Some('\u{b}'),
            'x' => digits(self, 2, 16, None),
            'u' => digits(self, 4, 16, None),
            'U' => digits(self, 8, 16, None),
            octal @ '0'..='7' => digits(self, 3, 8, Some(octal)),
            other => Some(other),
        }
    }
}

impl Iterator for Tokens<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        loop {
            let character = self.rest.next()?;
            match character {
                _ if character.is_whitespace() => continue,
                '/' if self.rest.peek() == Some(&'/') => while self.rest.next_if(|next| *next != '\n').is_some() {},
                '/' if self.rest.peek() == Some(&'*') => {
                    self.rest.next();
                    let mut previous = ' ';
                    for next in self.rest.by_ref() {
                        if previous == '*' && next == '/' {
                            break;
                        }
                        previous = next;
                    }
                }
                '"' => return Some(Token::Text(self.interpreted())),
                '`' => return Some(Token::Text(self.rest.by_ref().take_while(|next| *next != '`').collect())),
                _ if character.is_alphanumeric() || character == '_' => {
                    let mut name = String::from(character);
                    while let Some(next) = self.rest.next_if(|next| next.is_alphanumeric() || *next == '_') {
                        name.push(next);
                    }
                    return Some(Token::Name(name));
                }
                _ => return Some(Token::Punctuation(character)),
            }
        }
    }
}

/// The import paths a Go source's import declarations name, as the Go parser reads them: after the package clause,
/// each `import` declaration, of one spec or of a parenthesized group of them, until the first declaration that isn't
/// one. A spec is an optional name (`api`, `.`, `_`) and the path's string literal, interpreted or raw. Nothing for a
/// file without a package clause.
pub(super) fn imports(text: &str) -> Vec<String> {
    let mut tokens = Tokens::new(text).peekable();
    if tokens.next() != Some(Token::Name("package".to_owned())) || !matches!(tokens.next(), Some(Token::Name(_))) {
        return Vec::new();
    }
    let mut found = Vec::new();
    loop {
        while tokens.next_if_eq(&Token::Punctuation(';')).is_some() {}
        if tokens.next_if_eq(&Token::Name("import".to_owned())).is_none() {
            return found;
        }
        if tokens.next_if_eq(&Token::Punctuation('(')).is_none() {
            found.extend(spec(&mut tokens));
            continue;
        }
        loop {
            match tokens.peek() {
                None => return found,
                Some(Token::Punctuation(')')) => {
                    tokens.next();
                    break;
                }
                Some(Token::Punctuation(';')) => {
                    tokens.next();
                }
                Some(_) => match spec(&mut tokens) {
                    Some(path) => found.push(path),
                    // Not an import spec: the declaration is malformed, so nothing after it is read.
                    None => return found,
                },
            }
        }
    }
}

/// The path of one import spec: an optional name (`api`) or `.`, then a string literal.
fn spec(tokens: &mut std::iter::Peekable<Tokens>) -> Option<String> {
    if matches!(tokens.peek(), Some(Token::Name(_) | Token::Punctuation('.'))) {
        tokens.next();
    }
    match tokens.next()? {
        Token::Text(path) => Some(path),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_declarations_name_their_paths() {
        let text = "/* import \"before/package\" */\npackage main\n\nimport \"fmt\"\nimport api \"example.com/app/api\"\n/*\nimport \"in/a/comment\"\n*/\nimport (\n\t\"os\" // the OS\n\t_ \"embed\"\n\tsdk \"example.com/app/sdk\"\n)\n\nvar template = `\nimport \"example.com/app/runner\"\n`\n";
        assert_eq!(imports(text), ["fmt", "example.com/app/api", "os", "embed", "example.com/app/sdk"]);
    }

    #[test]
    fn the_header_is_read_wherever_go_allows_its_tokens() {
        // A byte order mark, a tab and a line break in the package clause, a raw string path, a dot import, and
        // specs separated by semicolons on one line.
        let text =
            "\u{feff}package\tmain;import (\"a\"; . `b/c`; d \"e/f\")\nimport\n\t\"g\"\nfunc main() {}\nimport \"after/a/declaration\"\n";
        assert_eq!(imports(text), ["a", "b/c", "e/f", "g"]);
        let clause = "package\nmain\n\nimport \"h\"\n";
        assert_eq!(imports(clause), ["h"]);
        // Escapes decode as Go decodes them.
        let escaped = "package main\nimport (\"example.com\\u002fapp\\x2fapi\"; \"a\\057b\"; \"q\\\"\\\\\")\n";
        assert_eq!(imports(escaped), ["example.com/app/api", "a/b", "q\"\\"]);
        assert!(imports("import \"no/package/clause\"\n").is_empty());
    }
}
