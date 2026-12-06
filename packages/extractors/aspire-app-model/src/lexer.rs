//! A tolerant C# lexer: enough of the language to read an AppHost's fluent
//! calls. Comments, preprocessor lines and `#:` file-based app directives are
//! skipped; strings keep their text when it is a constant (regular, verbatim,
//! raw, or interpolated without holes); anything else is an identifier, a
//! number or punctuation. It never fails: an unterminated string or comment
//! ends at the end of the file.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Ident,
    /// A string literal: its value when constant, `None` when interpolated with holes.
    Str(Option<String>),
    Number,
    Char,
    Punct,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: Kind,
    /// The source text (for a string, as written).
    pub text: String,
    pub line: usize,
}

impl Token {
    pub fn is(&self, punct: &str) -> bool {
        self.kind == Kind::Punct && self.text == punct
    }

    pub fn ident(&self) -> Option<&str> {
        (self.kind == Kind::Ident).then_some(self.text.as_str())
    }

    pub fn keyword(&self, word: &str) -> bool {
        self.kind == Kind::Ident && self.text == word
    }
}

const OPERATORS: [&str; 17] = [
    "??=", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "::", "+=", "-=", "*=", "/=", "++", "--",
];

pub(crate) fn lex(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut line = 1;
    // Whether only whitespace precedes `index` on its line, where `#` starts a directive.
    let mut line_start = true;
    while index < chars.len() {
        let character = chars[index];
        if character == '\n' {
            line += 1;
            index += 1;
            line_start = true;
            continue;
        }
        if character.is_whitespace() {
            index += 1;
            continue;
        }
        if character == '#' && line_start {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        line_start = false;
        let start = index;
        let start_line = line;
        if character == '/' && chars.get(index + 1) == Some(&'/') {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if character == '/' && chars.get(index + 1) == Some(&'*') {
            index += 2;
            while index < chars.len() && !(chars[index] == '*' && chars.get(index + 1) == Some(&'/')) {
                if chars[index] == '\n' {
                    line += 1;
                }
                index += 1;
            }
            index = (index + 2).min(chars.len());
            continue;
        }
        // String prefixes: `$`, `@`, `$@`, `@$`, any number of `$` before a raw string.
        let mut prefix = index;
        let mut interpolated = 0usize;
        let mut verbatim = false;
        while prefix < chars.len() && (chars[prefix] == '$' || chars[prefix] == '@') {
            if chars[prefix] == '$' {
                interpolated += 1;
            } else {
                verbatim = true;
            }
            prefix += 1;
        }
        if chars.get(prefix) == Some(&'"') && (prefix > index || character == '"') {
            let (value, end, lines) = string(&chars, prefix, interpolated, verbatim);
            line += lines;
            index = end;
            tokens.push(Token {
                kind: Kind::Str(value),
                text: chars[start..index].iter().collect(),
                line: start_line,
            });
            continue;
        }
        if character == '\'' {
            index += 1;
            while index < chars.len() && chars[index] != '\'' && chars[index] != '\n' {
                if chars[index] == '\\' {
                    index += 1;
                }
                index += 1;
            }
            index = (index + 1).min(chars.len());
            tokens.push(Token {
                kind: Kind::Char,
                text: chars[start..index].iter().collect(),
                line: start_line,
            });
            continue;
        }
        if character.is_alphabetic()
            || character == '_'
            || (character == '@' && chars.get(index + 1).is_some_and(|c| c.is_alphabetic() || *c == '_'))
        {
            if character == '@' {
                index += 1;
            }
            let begin = index;
            while index < chars.len() && (chars[index].is_alphanumeric() || chars[index] == '_') {
                index += 1;
            }
            tokens.push(Token {
                kind: Kind::Ident,
                text: chars[begin..index].iter().collect(),
                line: start_line,
            });
            continue;
        }
        if character.is_ascii_digit() {
            while index < chars.len()
                && (chars[index].is_alphanumeric()
                    || chars[index] == '_'
                    || (chars[index] == '.' && chars.get(index + 1).is_some_and(char::is_ascii_digit)))
            {
                index += 1;
            }
            tokens.push(Token {
                kind: Kind::Number,
                text: chars[start..index].iter().collect(),
                line: start_line,
            });
            continue;
        }
        let operator = OPERATORS.iter().find(|operator| {
            let length = operator.chars().count();
            index + length <= chars.len() && chars[index..index + length].iter().copied().eq(operator.chars())
        });
        let text = match operator {
            Some(operator) => (*operator).to_owned(),
            None => character.to_string(),
        };
        index += text.chars().count();
        tokens.push(Token {
            kind: Kind::Punct,
            text,
            line: start_line,
        });
    }
    tokens
}

/// Reads the string whose opening quote is at `quote`: its constant value
/// (`None` when interpolation holes make it computed), the index after it and
/// the newlines it spans.
fn string(chars: &[char], quote: usize, interpolated: usize, verbatim: bool) -> (Option<String>, usize, usize) {
    let mut quotes = 0;
    while chars.get(quote + quotes) == Some(&'"') {
        quotes += 1;
    }
    let mut lines = 0;
    let mut value = String::new();
    let mut holes = false;
    if quotes >= 3 && !verbatim {
        // A raw string: it ends at the same run of quotes; `{` runs as long as the `$` prefix open holes.
        let mut index = quote + quotes;
        while index < chars.len() {
            if chars[index] == '"' && (0..quotes).all(|offset| chars.get(index + offset) == Some(&'"')) {
                let text = raw_text(&value);
                return ((!holes).then_some(text), index + quotes, lines);
            }
            if interpolated > 0 && chars[index] == '{' && (0..interpolated).all(|offset| chars.get(index + offset) == Some(&'{')) {
                holes = true;
            }
            if chars[index] == '\n' {
                lines += 1;
            }
            value.push(chars[index]);
            index += 1;
        }
        return (None, chars.len(), lines);
    }
    if quotes == 2 && !verbatim {
        // `""`: the empty string.
        return (Some(String::new()), quote + 2, 0);
    }
    let mut index = quote + 1;
    let mut depth = 0usize;
    while index < chars.len() {
        let character = chars[index];
        if character == '\n' {
            lines += 1;
            if !verbatim && depth == 0 {
                // An unterminated regular string ends at its line.
                return (None, index, lines - 1);
            }
        }
        if depth > 0 {
            match character {
                '{' => depth += 1,
                '}' => depth -= 1,
                '"' => {
                    // A string inside a hole.
                    let (_, end, nested) = string(chars, index, 0, false);
                    lines += nested;
                    index = end;
                    continue;
                }
                _ => {}
            }
            index += 1;
            continue;
        }
        if interpolated > 0 && character == '{' {
            if chars.get(index + 1) == Some(&'{') {
                value.push('{');
                index += 2;
                continue;
            }
            holes = true;
            depth = 1;
            index += 1;
            continue;
        }
        if interpolated > 0 && character == '}' && chars.get(index + 1) == Some(&'}') {
            value.push('}');
            index += 2;
            continue;
        }
        if verbatim {
            if character == '"' {
                if chars.get(index + 1) == Some(&'"') {
                    value.push('"');
                    index += 2;
                    continue;
                }
                return ((!holes).then_some(value), index + 1, lines);
            }
        } else {
            if character == '\\' {
                if let Some(next) = chars.get(index + 1) {
                    value.push(match next {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        other => *other,
                    });
                }
                index += 2;
                continue;
            }
            if character == '"' {
                return ((!holes).then_some(value), index + 1, lines);
            }
        }
        value.push(character);
        index += 1;
    }
    (None, chars.len(), lines)
}

/// A multi-line raw string's content without its first and last lines' layout.
fn raw_text(value: &str) -> String {
    if !value.contains('\n') {
        return value.to_owned();
    }
    let lines: Vec<&str> = value.split('\n').collect();
    let indent = lines.last().map_or(0, |last| last.len() - last.trim_start().len());
    let body = &lines[1..lines.len() - 1];
    body.iter()
        .map(|line| line.get(indent.min(line.len())..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}
