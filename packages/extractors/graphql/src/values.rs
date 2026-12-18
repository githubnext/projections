//! Applied directives and the constant values their arguments and defaults give, as the parser reads them.

use crate::lexer::Token;
use crate::parser::Parser;
use crate::syntax::{ConstValue, Directive};
use anyhow::Result;

impl Parser<'_> {
    pub(crate) fn directives(&mut self) -> Result<Vec<Directive>> {
        let mut directives = vec![];
        while self.is('@') && matches!(self.peek_ahead(1), Some(Token::Name(_))) {
            self.at += 1;
            let name = self.name()?;
            let mut arguments = vec![];
            if self.eat('(') {
                while !self.eat(')') {
                    let argument = self.name()?;
                    self.expect(':')?;
                    arguments.push((argument, self.value()?));
                }
            }
            directives.push(Directive { name, arguments });
        }
        Ok(directives)
    }

    pub(crate) fn value(&mut self) -> Result<ConstValue> {
        let value = match self.peek().cloned() {
            Some(Token::Int(text)) => ConstValue::Int(text),
            Some(Token::Float(text)) => ConstValue::Float(text),
            Some(Token::String(text)) => ConstValue::String(text),
            Some(Token::Name(name)) => match name.as_str() {
                "true" => ConstValue::Boolean(true),
                "false" => ConstValue::Boolean(false),
                "null" => ConstValue::Null,
                _ => ConstValue::Enum(name),
            },
            Some(Token::Punctuator('$')) => {
                self.at += 1;
                return Ok(ConstValue::Variable(self.name()?));
            }
            Some(Token::Punctuator('[')) => {
                self.at += 1;
                self.nest()?;
                let mut items = vec![];
                while !self.eat(']') {
                    items.push(self.value()?);
                }
                self.unnest();
                return Ok(ConstValue::List(items));
            }
            Some(Token::Punctuator('{')) => {
                self.at += 1;
                self.nest()?;
                let mut fields = vec![];
                while !self.eat('}') {
                    let name = self.name()?;
                    self.expect(':')?;
                    fields.push((name, self.value()?));
                }
                self.unnest();
                return Ok(ConstValue::Object(fields));
            }
            _ => return self.unexpected("a value"),
        };
        self.at += 1;
        Ok(value)
    }
}
