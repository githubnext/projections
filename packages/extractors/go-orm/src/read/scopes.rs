//! Which block a file's tokens are in, as the reader visits them one by one: the package's, a function's (from its
//! `func` keyword, so its receiver, parameters and results are its body's), or a block within one.

use super::{Scope, closing};
use crate::lex::{Kind, Token};

/// The blocks a file opens and the one the tokens visited are in.
#[derive(Default)]
pub(super) struct Scopes {
    /// Each block's enclosing block, by its index: `None` for the package.
    pub(super) parents: Vec<Option<usize>>,
    open: Vec<usize>,
    /// A function's block, opened at its `func` keyword, and the index of the brace that opens its body.
    body: Option<(usize, usize)>,
    pub(super) current: Scope,
}

impl Scopes {
    /// Visits the token at `at`.
    pub(super) fn visit(&mut self, tokens: &[Token], at: usize) {
        match &tokens[at].kind {
            Kind::Punct('{') => {
                let block = match self.body.take() {
                    Some((brace, block)) if brace == at => block,
                    pending => {
                        self.body = pending;
                        self.block()
                    }
                };
                self.open.push(block);
                self.current = Some(block);
            }
            Kind::Punct('}') => {
                if let Some(block) = self.open.pop() {
                    self.current = self.parents[block];
                }
            }
            Kind::Ident(keyword) if keyword == "func" => {
                if let Some(brace) = body(tokens, at) {
                    let block = self.block();
                    self.body = Some((brace, block));
                    self.current = Some(block);
                }
            }
            _ => {}
        }
    }

    /// A new block, within the one open.
    fn block(&mut self) -> usize {
        self.parents.push(self.open.last().copied());
        self.parents.len() - 1
    }
}

/// The index of the brace that opens the body of the function whose `func` keyword is at `at`, `None` for a function
/// type: past a receiver, a name (and type parameters), the parameters and the results.
fn body(tokens: &[Token], at: usize) -> Option<usize> {
    let mut index = at + 1;
    if tokens.get(index)?.is('(') {
        index = closing(tokens, index);
    }
    if tokens.get(index)?.ident().is_some() && tokens.get(index + 1).is_some_and(|token| token.is('(') || token.is('[')) {
        index += 1;
        if tokens[index].is('[') {
            index = closing(tokens, index);
        }
        if !tokens.get(index)?.is('(') {
            return None;
        }
        index = closing(tokens, index);
    }
    if tokens.get(index)?.is('(') {
        index = closing(tokens, index);
    }
    loop {
        let token = tokens.get(index)?;
        let literal_type = token.is_ident("struct") || token.is_ident("interface");
        index = match &token.kind {
            Kind::Punct('{') => return Some(index),
            Kind::Ident(_) if literal_type && tokens.get(index + 1).is_some_and(|next| next.is('{')) => closing(tokens, index + 1),
            Kind::Ident(_) | Kind::Punct('*' | '.' | ']') => index + 1,
            Kind::Punct('[') => closing(tokens, index),
            _ => return None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::tokens;

    #[test]
    fn function_bodies_and_function_types() {
        let source = tokens(
            "func f(cb func(int) error) (db *gorm.DB, err error) {}\nfunc (s *Store) Get[T any]() map[string]T {}\nvar g func() error\nfunc h() interface{} {}\n",
        );
        let bodies: Vec<Option<usize>> = source
            .iter()
            .enumerate()
            .filter(|(_, token)| token.is_ident("func"))
            .map(|(at, _)| body(&source, at).map(|brace| source[brace].line))
            .collect();
        assert_eq!(bodies, [Some(1), None, Some(2), None, Some(4)]);
    }
}
