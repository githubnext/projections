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

mod strings;
mod words;

use strings::string;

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
            index = words::line_end(&chars, index);
            continue;
        }
        line_start = false;
        if let Some((end, lines)) = words::comment(&chars, index) {
            index = end;
            line += lines;
            continue;
        }
        let start = index;
        let start_line = line;
        let (kind, text, end) = match words::string_prefix(&chars, index) {
            Some((quote, interpolated, verbatim)) => {
                let (value, end, lines) = string(&chars, quote, interpolated, verbatim);
                line += lines;
                (Kind::Str(value), chars[start..end].iter().collect(), end)
            }
            None => words::word(&chars, index),
        };
        index = end;
        tokens.push(Token {
            kind,
            text,
            line: start_line,
        });
    }
    tokens
}
