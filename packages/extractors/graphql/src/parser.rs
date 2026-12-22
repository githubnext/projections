//! Reads the type system part of GraphQL's grammar into the syntax tree ([`crate::syntax`]): schema, type and
//! directive definitions and their extensions. Operations and fragments, which a schema file may hold beside them, are
//! skipped and counted.

use crate::constants::MAX_NESTING;
use crate::lexer::{Lexed, Token, lex};
use crate::syntax::{
    Definition, DirectiveDefinition, Document, EnumValue, Field, InputValue, Location, SchemaDefinition, TypeDefinition, TypeKind, TypeRef,
};
use anyhow::{Result, bail};
use projections_extractor_sdk::{Diagnostic, fail};

/// The definitions of the GraphQL document `source`, read from `file`. A syntax error fails at the file and line.
pub fn parse(file: &str, source: &str) -> Result<Document> {
    let tokens = lex(source).map_err(|error| syntax(file, &error))?;
    let mut parser = Parser {
        file,
        tokens,
        at: 0,
        depth: 0,
    };
    let mut definitions = vec![];
    while parser.peek().is_some() {
        definitions.push(parser.definition().map_err(|error| syntax(file, &error))?);
    }
    Ok(Document {
        file: file.to_owned(),
        definitions,
    })
}

/// The failure of `file`'s syntax `error`, as the lexer and parser say it (`line 3: expected …`), at its line.
fn syntax(file: &str, error: &anyhow::Error) -> anyhow::Error {
    let message = format!("{error:#}");
    let located = message
        .strip_prefix("line ")
        .and_then(|rest| rest.split_once(": "))
        .and_then(|(line, rest)| Some((line.parse::<u64>().ok()?, rest)));
    let first = match located {
        Some((line, rest)) => Diagnostic::new(rest).at(file, Some(line)),
        None => Diagnostic::new(message.as_str()).at(file, None),
    };
    fail(
        "A GraphQL file doesn't parse: fix its syntax, or leave it out with inputs.exclude",
        Some(first),
    )
}

pub(crate) struct Parser<'a> {
    file: &'a str,
    tokens: Vec<Lexed>,
    pub(crate) at: usize,
    /// How deeply the list type or constant value being read nests.
    depth: usize,
}

impl Parser<'_> {
    pub(crate) fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|lexed| &lexed.token)
    }

    pub(crate) fn peek_ahead(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.at + ahead).map(|lexed| &lexed.token)
    }

    fn line(&self) -> usize {
        self.tokens.get(self.at).or(self.tokens.last()).map_or(1, |lexed| lexed.line)
    }

    fn location(&self) -> Location {
        Location {
            file: self.file.to_owned(),
            line: self.line(),
        }
    }

    pub(crate) fn unexpected<T>(&self, expected: &str) -> Result<T> {
        let found = match self.peek() {
            None => "the end of the file".to_owned(),
            Some(Token::Punctuator(c)) => format!("`{c}`"),
            Some(Token::Spread) => "`...`".to_owned(),
            Some(Token::Name(name)) => format!("`{name}`"),
            Some(Token::Int(text) | Token::Float(text)) => format!("`{text}`"),
            Some(Token::String(_)) => "a string".to_owned(),
        };
        bail!("line {}: expected {expected}, found {found}", self.line())
    }

    fn bump(&mut self) -> Option<Token> {
        let token = self.peek().cloned();
        self.at += 1;
        token
    }

    pub(crate) fn is(&self, c: char) -> bool {
        self.peek() == Some(&Token::Punctuator(c))
    }

    fn is_keyword(&self, keyword: &str) -> bool {
        matches!(self.peek(), Some(Token::Name(name)) if name == keyword)
    }

    pub(crate) fn eat(&mut self, c: char) -> bool {
        let found = self.is(c);
        if found {
            self.at += 1;
        }
        found
    }

    pub(crate) fn expect(&mut self, c: char) -> Result<()> {
        if self.eat(c) { Ok(()) } else { self.unexpected(&format!("`{c}`")) }
    }

    pub(crate) fn name(&mut self) -> Result<String> {
        match self.peek() {
            Some(Token::Name(name)) => {
                let name = name.clone();
                self.at += 1;
                Ok(name)
            }
            _ => self.unexpected("a name"),
        }
    }

    fn keyword(&mut self, keyword: &str) -> Result<()> {
        if self.is_keyword(keyword) {
            self.at += 1;
            Ok(())
        } else {
            self.unexpected(&format!("`{keyword}`"))
        }
    }

    fn description(&mut self) -> Option<String> {
        match self.peek() {
            Some(Token::String(text)) => {
                let text = text.clone();
                self.at += 1;
                Some(text)
            }
            _ => None,
        }
    }

    fn definition(&mut self) -> Result<Definition> {
        let at = self.location();
        if self.is('{') {
            self.skip_executable()?;
            return Ok(Definition::Executable(at));
        }
        let description = self.description();
        let at = self.location();
        let keyword = match self.peek() {
            Some(Token::Name(name)) => name.clone(),
            _ => return self.unexpected("a definition"),
        };
        if description.is_none() && matches!(keyword.as_str(), "query" | "mutation" | "subscription" | "fragment") {
            self.skip_executable()?;
            return Ok(Definition::Executable(at));
        }
        self.at += 1;
        let extend = keyword == "extend";
        let keyword = if extend { self.name()? } else { keyword };
        if extend && description.is_some() {
            bail!("line {}: an extension can't have a description", at.line);
        }
        match keyword.as_str() {
            "schema" => self.schema(extend, description, at).map(Definition::Schema),
            "directive" if !extend => self.directive_definition(description, at).map(Definition::Directive),
            other => match TypeKind::of_keyword(other) {
                Some(kind) => self.type_definition(kind, extend, description, at).map(Definition::Type),
                None => bail!("line {}: expected a definition, found `{other}`", at.line),
            },
        }
    }

    /// Skips an operation or fragment: what comes before its selection set (whose parentheses may hold objects), then
    /// the selection set.
    fn skip_executable(&mut self) -> Result<()> {
        let mut parentheses = 0usize;
        loop {
            match self.bump() {
                None => return self.unexpected("a selection set"),
                Some(Token::Punctuator('(')) => parentheses += 1,
                Some(Token::Punctuator(')')) => parentheses = parentheses.saturating_sub(1),
                Some(Token::Punctuator('{')) if parentheses == 0 => break,
                _ => {}
            }
        }
        let mut depth = 1usize;
        while depth > 0 {
            match self.bump() {
                None => return self.unexpected("`}`"),
                Some(Token::Punctuator('{')) => depth += 1,
                Some(Token::Punctuator('}')) => depth -= 1,
                _ => {}
            }
        }
        Ok(())
    }

    fn schema(&mut self, extend: bool, description: Option<String>, at: Location) -> Result<SchemaDefinition> {
        let directives = self.directives()?;
        let mut roots = vec![];
        if self.eat('{') {
            while !self.eat('}') {
                let operation = self.name()?;
                self.expect(':')?;
                roots.push((operation, self.name()?));
            }
        } else if !extend {
            return self.unexpected("`{`");
        }
        Ok(SchemaDefinition {
            extend,
            description,
            directives,
            roots,
            at,
        })
    }

    fn type_definition(&mut self, kind: TypeKind, extend: bool, description: Option<String>, at: Location) -> Result<TypeDefinition> {
        let name = self.name()?;
        let mut definition = TypeDefinition {
            kind,
            extend,
            description,
            name,
            interfaces: vec![],
            directives: vec![],
            fields: vec![],
            input_fields: vec![],
            values: vec![],
            members: vec![],
            at,
        };
        if matches!(kind, TypeKind::Object | TypeKind::Interface) && self.is_keyword("implements") {
            self.at += 1;
            self.eat('&');
            definition.interfaces.push(self.name()?);
            while self.eat('&') {
                definition.interfaces.push(self.name()?);
            }
        }
        definition.directives = self.directives()?;
        match kind {
            TypeKind::Object | TypeKind::Interface if self.eat('{') => {
                while !self.eat('}') {
                    definition.fields.push(self.field()?);
                }
            }
            TypeKind::Input if self.eat('{') => {
                while !self.eat('}') {
                    definition.input_fields.push(self.input_value()?);
                }
            }
            TypeKind::Enum if self.eat('{') => {
                while !self.eat('}') {
                    let description = self.description();
                    let at = self.location();
                    let name = self.name()?;
                    let directives = self.directives()?;
                    definition.values.push(EnumValue {
                        description,
                        name,
                        directives,
                        at,
                    });
                }
            }
            TypeKind::Union if self.eat('=') => {
                self.eat('|');
                definition.members.push(self.name()?);
                while self.eat('|') {
                    definition.members.push(self.name()?);
                }
            }
            _ => {}
        }
        Ok(definition)
    }

    fn field(&mut self) -> Result<Field> {
        let description = self.description();
        let at = self.location();
        let name = self.name()?;
        let arguments = self.arguments_definition()?;
        self.expect(':')?;
        let ty = self.type_ref()?;
        let directives = self.directives()?;
        Ok(Field {
            description,
            name,
            arguments,
            ty,
            directives,
            at,
        })
    }

    fn arguments_definition(&mut self) -> Result<Vec<InputValue>> {
        let mut arguments = vec![];
        if self.eat('(') {
            while !self.eat(')') {
                arguments.push(self.input_value()?);
            }
        }
        Ok(arguments)
    }

    fn input_value(&mut self) -> Result<InputValue> {
        let description = self.description();
        let at = self.location();
        let name = self.name()?;
        self.expect(':')?;
        let ty = self.type_ref()?;
        let default = if self.eat('=') { Some(self.value()?) } else { None };
        let directives = self.directives()?;
        Ok(InputValue {
            description,
            name,
            ty,
            default,
            directives,
            at,
        })
    }

    /// Enters one more level of a list type or a constant list or object, failing past [`MAX_NESTING`].
    pub(crate) fn nest(&mut self) -> Result<()> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            bail!("line {}: nested more than {MAX_NESTING} levels deep", self.line());
        }
        Ok(())
    }

    /// Leaves the level [`Parser::nest`] entered.
    pub(crate) fn unnest(&mut self) {
        self.depth -= 1;
    }

    fn type_ref(&mut self) -> Result<TypeRef> {
        let ty = if self.eat('[') {
            self.nest()?;
            let inner = self.type_ref()?;
            self.unnest();
            self.expect(']')?;
            TypeRef::List(Box::new(inner))
        } else {
            TypeRef::Named(self.name()?)
        };
        Ok(if self.eat('!') { TypeRef::NonNull(Box::new(ty)) } else { ty })
    }

    fn directive_definition(&mut self, description: Option<String>, at: Location) -> Result<DirectiveDefinition> {
        self.expect('@')?;
        let name = self.name()?;
        let arguments = self.arguments_definition()?;
        let repeatable = self.is_keyword("repeatable");
        if repeatable {
            self.at += 1;
        }
        self.keyword("on")?;
        self.eat('|');
        let mut locations = vec![self.name()?];
        while self.eat('|') {
            locations.push(self.name()?);
        }
        Ok(DirectiveDefinition {
            description,
            name,
            arguments,
            repeatable,
            locations,
            at,
        })
    }
}
