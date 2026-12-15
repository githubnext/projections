//! Type arguments in expressions, such as Java's `Collections.<String, Long>emptyMap()`
//! and Kotlin's `mutableMapOf<String, Long>()`: skipped as one unit, so their
//! commas don't end a field or a parameter, and told apart from comparisons.

use super::Parser;
use crate::lex::Tok;
use anyhow::Result;

/// Whether a token may appear inside type arguments.
fn in_type_arguments(token: &Tok) -> bool {
    matches!(token, Tok::Ident(_))
        || matches!(
            token,
            Tok::Punct('.' | ',' | '?' | '*' | '<' | '>' | '@' | '(' | ')' | '[' | ']' | ':' | '-')
        )
}

impl Parser<'_> {
    /// The offset just past the `>` closing type arguments at the current `<`, if
    /// what follows `<` reads as type arguments.
    fn type_arguments_end(&self) -> Option<usize> {
        let mut depth = 0usize;
        let mut offset = 0;
        loop {
            let token = self.tok_at(offset)?;
            if !in_type_arguments(token) {
                return None;
            }
            match token {
                Tok::Punct('<') => depth += 1,
                Tok::Punct('-') if self.at_offset(offset + 1, '>') => offset += 1,
                Tok::Punct('>') => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(offset + 1);
                    }
                }
                _ => {}
            }
            offset += 1;
        }
    }

    /// Skips explicit type arguments of a call at `<`, and whether there were
    /// some: after `.` (Java's `Collections.<K, V>emptyMap()`), or after a name and
    /// before a call, a lambda or `::` (Kotlin's `mutableMapOf<K, V>()`).
    pub(super) fn skip_type_arguments(&mut self) -> Result<bool> {
        if !self.at('<') || self.i == 0 {
            return Ok(false);
        }
        let after_dot = self.t[self.i - 1].tok == Tok::Punct('.');
        let after_name = matches!(self.t[self.i - 1].tok, Tok::Ident(_));
        let Some(end) = self.type_arguments_end() else {
            return Ok(false);
        };
        let call = self.at_offset(end, '(')
            || self.at_offset(end, '{')
            || self.at_offset(end, '.')
            || (self.at_offset(end, ':') && self.at_offset(end + 1, ':'));
        if !(after_dot || (after_name && call)) {
            return Ok(false);
        }
        self.skip_angles()?;
        Ok(true)
    }
}
