//! Fluent calls: an application's configuration methods return it, so `app.enableVersioning().setGlobalPrefix('api')`
//! calls `setGlobalPrefix` on `app`.

use crate::lexer::{Kind, Token};
use std::collections::HashMap;

/// The opening bracket of each closing one in `tokens`, by index.
pub(super) fn openers(tokens: &[Token]) -> HashMap<usize, usize> {
    let mut openers = HashMap::new();
    for (open, token) in tokens.iter().enumerate() {
        if let Some(closer) = token.closer {
            openers.insert(open + closer, open);
        }
    }
    openers
}

/// The names that begin the chain a call's `.` follows, and the index of the first, when the `)` at `close` before it
/// ends one or more method calls on names: `app` in `app.enableVersioning(…).setGlobalPrefix(…)`, `this.app` in
/// `this.app.use(…).setGlobalPrefix(…)`; none when the chain doesn't begin with names.
pub(super) fn base<'t>(tokens: &'t [Token], openers: &HashMap<usize, usize>, close: usize) -> Option<(Vec<&'t str>, usize)> {
    let mut close = close;
    loop {
        let method = openers.get(&close)?.checked_sub(1)?;
        let dot = method.checked_sub(1)?;
        if tokens[method].kind != Kind::Ident || !(tokens[dot].is(".") || tokens[dot].is("?.")) {
            return None;
        }
        let before = dot.checked_sub(1)?;
        if tokens[before].is(")") {
            close = before;
            continue;
        }
        if tokens[before].kind != Kind::Ident {
            return None;
        }
        let mut first = before;
        while first >= 2 && (tokens[first - 1].is(".") || tokens[first - 1].is("?.")) && tokens[first - 2].kind == Kind::Ident {
            first -= 2;
        }
        let names = (first..=before).step_by(2).map(|index| tokens[index].text.as_str()).collect();
        return Some((names, first));
    }
}
