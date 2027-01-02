//! Whether a definition catalog's reworded message is a MessageFormat 2 message, as the renderer SDK reads one: its
//! syntax, as `messageformat`'s `parseMessage` reads it, and its data model, as its `validate` checks it (the
//! renderer SDK's `messageArguments`). A message that fails either is what the edge would warn of and fall back to
//! the English for, so the CLI refuses it when it reads the catalog. `packages/schemas/fixtures/message-syntax.json`
//! holds this and the library to the same verdicts.
//!
//! This only decides whether a message reads: it formats nothing, and which functions a message calls is the edge's
//! concern. Names, option names and keys are compared as written; `messageformat` compares them after NFC
//! normalization, so two spellings of one name that only normalization makes equal pass here and fail at the edge.

use validate::{Declaration, Expression, Message, Selector, Value, Variant, validate};

mod expression;
mod validate;

/// Why a message isn't MessageFormat 2, with `messageformat`'s name for the error (`kind`) and where it is found, in
/// characters from the message's start (`at`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub kind: &'static str,
    pub at: usize,
}

impl SyntaxError {
    /// What the error means, in words.
    pub fn reason(&self) -> &'static str {
        match self.kind {
            "missing-syntax" => "something is missing, such as a closing } or }}, a | or a space",
            "empty-token" => "a name, a value or an expression is empty",
            "bad-escape" => r"a \ escapes something other than \, {, | or }",
            "extra-content" => "text follows the message's }}",
            "bad-input-expression" => ".input declares something other than a $variable",
            "duplicate-option-name" => "an option is given twice",
            "duplicate-attribute" => "an attribute is given twice",
            "key-mismatch" => "a variant has a different number of keys than .match has selectors",
            "missing-fallback" => "no variant has only * keys, the one taken when no other matches",
            "missing-selector-annotation" => ".match selects on a variable that no declaration gives a function",
            "duplicate-declaration" => "a variable is declared twice, or declared after it is used",
            "duplicate-variant" => "two variants have the same keys",
            _ => {
                "a character is out of place, such as a } outside an expression or a word where an expression expects a $variable, a :function or markup"
            }
        }
    }
}

type Parsed<T> = Result<T, SyntaxError>;

/// Unicode's bidirectional marks, which may surround a name and which whitespace may include.
const BIDI: [char; 7] = ['\u{061C}', '\u{200E}', '\u{200F}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];
/// MessageFormat 2's whitespace.
const WHITESPACE: [char; 5] = ['\t', '\n', '\r', ' ', '\u{3000}'];

/// A character of a name or of an unquoted literal.
fn is_name_char(c: char) -> bool {
    let supplementary = u32::from(c) >= 0x1_0000 && u32::from(c) & 0xFFFF <= 0xFFFD;
    supplementary
        || matches!(c,
            '-' | '.' | '+' | '0'..='9' | 'A'..='Z' | '_' | 'a'..='z'
            | '\u{A1}'..='\u{61B}' | '\u{61D}'..='\u{167F}' | '\u{1681}'..='\u{1FFF}' | '\u{200B}'..='\u{200D}'
            | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205E}' | '\u{2060}'..='\u{2065}' | '\u{206A}'..='\u{2FFF}'
            | '\u{3001}'..='\u{D7FF}' | '\u{E000}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}')
}

/// Where whitespace must be: nowhere, always, or unless the next character is one of these.
#[derive(Clone, Copy)]
enum Space {
    Optional,
    Required,
    RequiredUnless(&'static str),
}

/// `messageformat`'s `parseMessage`, over the message's characters.
struct Parser {
    source: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.source.get(self.pos).copied()
    }

    fn after(&self, offset: usize) -> Option<char> {
        self.source.get(self.pos + offset).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(index, c)| self.after(index) == Some(c))
    }

    fn error(&self, kind: &'static str) -> SyntaxError {
        SyntaxError { kind, at: self.pos }
    }

    fn expect(&mut self, text: &str, consume: bool) -> Parsed<()> {
        if !self.starts_with(text) {
            return Err(self.error("missing-syntax"));
        }
        if consume {
            self.pos += text.chars().count();
        }
        Ok(())
    }

    fn skip(&mut self, skipped: impl Fn(char) -> bool) -> bool {
        let start = self.pos;
        while self.peek().is_some_and(&skipped) {
            self.pos += 1;
        }
        self.pos > start
    }

    fn space(&mut self, space: Space) -> Parsed<()> {
        let mut spaced = false;
        if !matches!(space, Space::Optional) {
            self.skip(|c| BIDI.contains(&c));
            spaced = self.skip(|c| WHITESPACE.contains(&c));
        }
        self.skip(|c| BIDI.contains(&c) || WHITESPACE.contains(&c));
        let excused = match space {
            Space::Optional => true,
            Space::Required => false,
            Space::RequiredUnless(next) => self.peek().is_some_and(|c| next.contains(c)),
        };
        if spaced || excused {
            Ok(())
        } else {
            Err(self.error("missing-syntax"))
        }
    }

    fn message(&mut self) -> Parsed<Message> {
        let declarations = self.declarations()?;
        if self.starts_with(".match") {
            return self.select(declarations);
        }
        let quoted = !declarations.is_empty() || self.starts_with("{{");
        if !quoted {
            self.pos = 0;
        }
        self.pattern(quoted)?;
        if quoted {
            self.space(Space::Optional)?;
            if self.pos < self.source.len() {
                return Err(self.error("extra-content"));
            }
        }
        Ok(Message {
            declarations,
            selectors: Vec::new(),
            variants: Vec::new(),
        })
    }

    fn select(&mut self, declarations: Vec<Declaration>) -> Parsed<Message> {
        self.pos += ".match".len();
        self.space(Space::Required)?;
        let mut selectors = Vec::new();
        while self.peek() == Some('$') {
            let at = self.pos;
            selectors.push(Selector {
                at,
                name: self.variable()?,
            });
            self.space(Space::Required)?;
        }
        if selectors.is_empty() {
            return Err(self.error("empty-token"));
        }
        let mut variants = Vec::new();
        while self.pos < self.source.len() {
            variants.push(self.variant()?);
            self.space(Space::Optional)?;
        }
        Ok(Message {
            declarations,
            selectors,
            variants,
        })
    }

    fn variant(&mut self) -> Parsed<Variant> {
        let at = self.pos;
        let mut keys = Vec::new();
        while self.pos < self.source.len() {
            self.space(if keys.is_empty() {
                Space::Optional
            } else {
                Space::RequiredUnless("{")
            })?;
            match self.peek() {
                Some('{') => break,
                Some('*') => {
                    keys.push(None);
                    self.pos += 1;
                }
                _ => keys.push(self.literal(true)?),
            }
        }
        self.pattern(true)?;
        Ok(Variant { at, keys })
    }

    fn pattern(&mut self, quoted: bool) -> Parsed<()> {
        if quoted {
            self.expect("{{", true)?;
        }
        while let Some(c) = self.peek() {
            match c {
                '{' => {
                    self.expression(true)?;
                }
                '}' if quoted => break,
                '}' => return Err(self.error("parse-error")),
                _ => self.text()?,
            }
        }
        if quoted {
            self.expect("}}", true)?;
        }
        Ok(())
    }

    fn declarations(&mut self) -> Parsed<Vec<Declaration>> {
        let mut declarations = Vec::new();
        self.space(Space::Optional)?;
        while self.peek() == Some('.') {
            if self.starts_with(".input") {
                declarations.push(self.input()?);
            } else if self.starts_with(".local") {
                declarations.push(self.local()?);
            } else if self.starts_with(".match") {
                break;
            } else {
                return Err(self.error("parse-error"));
            }
            self.space(Space::Optional)?;
        }
        Ok(declarations)
    }

    fn input(&mut self) -> Parsed<Declaration> {
        let at = self.pos;
        self.pos += ".input".len();
        self.space(Space::Optional)?;
        self.expect("{", false)?;
        let start = self.pos;
        let value = self.expression(false)?;
        match value {
            Some(Expression {
                arg: Some(Value::Variable(ref name)),
                ..
            }) => Ok(Declaration {
                at,
                local: false,
                name: name.clone(),
                value: value.expect("an expression"),
            }),
            _ => Err(SyntaxError {
                kind: "bad-input-expression",
                at: start,
            }),
        }
    }

    fn local(&mut self) -> Parsed<Declaration> {
        let at = self.pos;
        self.pos += ".local".len();
        self.space(Space::Required)?;
        self.expect("$", true)?;
        let name = self.name()?;
        self.space(Space::Optional)?;
        self.expect("=", true)?;
        self.space(Space::Optional)?;
        self.expect("{", false)?;
        // Without markup, an expression is never markup.
        let value = self.expression(false)?.expect("an expression");
        Ok(Declaration {
            at,
            local: true,
            name,
            value,
        })
    }
}

/// Whether `source` is a MessageFormat 2 message the renderer SDK reads, and else why not.
pub fn check_message(source: &str) -> Result<(), SyntaxError> {
    let mut parser = Parser {
        source: source.chars().collect(),
        pos: 0,
    };
    let message = parser.message()?;
    validate(&message)
}
