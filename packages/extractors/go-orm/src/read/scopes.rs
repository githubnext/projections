//! Which scope a file's tokens are in, as the reader visits them one by one.

use super::Scope;
use crate::lex::{Kind, Token};

/// Which scope the tokens read are in: the package's, or a top-level function's from its `func` keyword on.
#[derive(Default)]
pub(super) struct Scopes {
    depth: usize,
    functions: usize,
    pub(super) current: Scope,
}

impl Scopes {
    pub(super) fn visit(&mut self, token: &Token) {
        match token.kind {
            Kind::Punct('{') => self.depth += 1,
            Kind::Punct('}') => self.depth = self.depth.saturating_sub(1),
            _ if self.depth > 0 => {}
            Kind::Ident(ref keyword) if keyword == "func" => {
                self.current = Some(self.functions);
                self.functions += 1;
            }
            Kind::Ident(ref keyword) if ["var", "const", "type", "import"].contains(&keyword.as_str()) => self.current = None,
            _ => {}
        }
    }
}
