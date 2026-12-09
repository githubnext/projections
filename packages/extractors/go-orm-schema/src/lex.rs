//! Go source as tokens: identifiers, string literals (a raw string's text as written, an interpreted one's without
//! its quotes), punctuation, and the line breaks Go ends statements at. Comments are skipped.

/// One token and the line it starts on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub kind: Kind,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Ident(String),
    /// A string literal's value: a raw string's text, or an interpreted string's text between its quotes.
    Str(String),
    /// A number or rune literal, as written.
    Number(String),
    Punct(char),
    /// The end of a line outside a comment or raw string.
    Newline,
}

impl Token {
    pub fn ident(&self) -> Option<&str> {
        match &self.kind {
            Kind::Ident(name) => Some(name),
            _ => None,
        }
    }

    pub fn is(&self, character: char) -> bool {
        self.kind == Kind::Punct(character)
    }

    pub fn is_ident(&self, name: &str) -> bool {
        self.ident() == Some(name)
    }
}

/// The tokens of Go `source`.
pub(crate) fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut at = 0;
    while at < chars.len() {
        let character = chars[at];
        let start = line;
        match character {
            '\n' => {
                tokens.push(Token { kind: Kind::Newline, line });
                line += 1;
                at += 1;
            }
            _ if character.is_whitespace() => at += 1,
            '/' if chars.get(at + 1) == Some(&'/') => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '/' if chars.get(at + 1) == Some(&'*') => {
                at += 2;
                while at < chars.len() && !(chars[at] == '*' && chars.get(at + 1) == Some(&'/')) {
                    if chars[at] == '\n' {
                        line += 1;
                    }
                    at += 1;
                }
                at += 2;
            }
            '`' => {
                let end = (at + 1..chars.len()).find(|index| chars[*index] == '`').unwrap_or(chars.len());
                let text: String = chars[at + 1..end].iter().collect();
                line += text.matches('\n').count();
                tokens.push(Token {
                    kind: Kind::Str(text),
                    line: start,
                });
                at = end + 1;
            }
            '"' | '\'' => {
                let mut end = at + 1;
                while end < chars.len() && chars[end] != character && chars[end] != '\n' {
                    end += if chars[end] == '\\' { 2 } else { 1 };
                }
                let end = end.min(chars.len());
                let text: String = chars[at + 1..end].iter().collect();
                let kind = if character == '"' { Kind::Str(text) } else { Kind::Number(text) };
                tokens.push(Token { kind, line: start });
                at = end + 1;
            }
            _ if character.is_alphabetic() || character == '_' => {
                let end = (at..chars.len())
                    .find(|index| !(chars[*index].is_alphanumeric() || chars[*index] == '_'))
                    .unwrap_or(chars.len());
                tokens.push(Token {
                    kind: Kind::Ident(chars[at..end].iter().collect()),
                    line,
                });
                at = end;
            }
            _ if character.is_ascii_digit() => {
                let end = (at..chars.len())
                    .find(|index| !(chars[*index].is_alphanumeric() || chars[*index] == '.' || chars[*index] == '_'))
                    .unwrap_or(chars.len());
                tokens.push(Token {
                    kind: Kind::Number(chars[at..end].iter().collect()),
                    line,
                });
                at = end;
            }
            _ => {
                tokens.push(Token {
                    kind: Kind::Punct(character),
                    line,
                });
                at += 1;
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_comments_and_lines() {
        let found = tokens("type A struct { // a comment\n\tID int64 `xorm:\"pk autoincr\"` /* more */\n}\n");
        let kinds: Vec<&Kind> = found.iter().map(|token| &token.kind).collect();
        assert_eq!(kinds[0], &Kind::Ident("type".into()));
        assert!(kinds.contains(&&Kind::Str("xorm:\"pk autoincr\"".into())));
        let tag = found.iter().find(|token| matches!(token.kind, Kind::Str(_))).unwrap();
        assert_eq!(tag.line, 2);
        assert_eq!(found.iter().filter(|token| token.kind == Kind::Newline).count(), 3);
    }
}
