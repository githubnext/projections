//! Variable expansion, from the defaults a Containerfile declares and nothing else, bounded: what one instruction's
//! expansions give is at most [`MAX_EXPANDED`] bytes, so `ARG A="${A}${A}"` repeated can't exhaust memory.

use std::cell::Cell;
use std::collections::BTreeMap;

/// What the variables in scope expand to: `None` for one declared without a default.
pub(crate) type Scope = BTreeMap<String, Option<String>>;

/// The most the expansions of one instruction may give, in bytes. Past it, the instruction is skipped with a warning
/// naming its line.
pub const MAX_EXPANDED: usize = 64 * 1024;

/// Expands one instruction's text from `scope`, within [`MAX_EXPANDED`] bytes in all.
pub(crate) struct Expander<'s> {
    scope: &'s Scope,
    left: Cell<usize>,
    spent: Cell<bool>,
}

impl<'s> Expander<'s> {
    pub(crate) fn new(scope: &'s Scope) -> Self {
        Expander {
            scope,
            left: Cell::new(MAX_EXPANDED),
            spent: Cell::new(false),
        }
    }

    /// `text` expanded, and the variables it couldn't expand; nothing once the instruction's expansions are past the
    /// limit ([`Expander::spent`]).
    pub(crate) fn expand(&self, text: &str) -> (String, Vec<String>) {
        if self.spent.get() {
            return (String::new(), vec![]);
        }
        match expand_within(text, self.scope, self.left.get()) {
            Some((out, unresolved)) => {
                self.left.set(self.left.get() - out.len());
                (out, unresolved)
            }
            None => {
                self.spent.set(true);
                (String::new(), vec![])
            }
        }
    }

    /// Whether the instruction's expansions went past the limit, so what they gave is incomplete.
    pub(crate) fn spent(&self) -> bool {
        self.spent.get()
    }
}

/// `text` with `$NAME`, `${NAME}` and `${NAME:-default}` expanded from `scope`, and the variables it couldn't expand,
/// left as written; `None` when it would give more than `limit` bytes. `$(…)` and anything else after a `$` stays as
/// written.
pub(crate) fn expand_within(text: &str, scope: &Scope, limit: usize) -> Option<(String, Vec<String>)> {
    let mut out = String::with_capacity(text.len().min(limit));
    let mut unresolved = vec![];
    let push = |out: &mut String, piece: &str| (out.len() + piece.len() <= limit).then(|| out.push_str(piece));
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        push(&mut out, &rest[..at])?;
        let after = &rest[at + 1..];
        let (written, name, fallback, length) = if let Some(braced) = after.strip_prefix('{') {
            let Some(end) = braced.find('}') else {
                // An unclosed `${` is text, as written.
                push(&mut out, &rest[at..])?;
                return Some((out, unresolved));
            };
            let inner = &braced[..end];
            let (name, fallback) = match inner.split_once(":-").or_else(|| inner.split_once('-')) {
                Some((name, fallback)) => (name, Some(fallback)),
                None => (inner, None),
            };
            (&rest[at..at + end + 3], name, fallback, end + 3)
        } else {
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            (&rest[at..at + end + 1], &after[..end], None, end + 1)
        };
        let valid = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        match (valid, scope.get(name).and_then(Option::as_deref), fallback) {
            (true, Some(value), _) => push(&mut out, value)?,
            (true, None, Some(fallback)) => push(&mut out, fallback)?,
            (true, None, _) => {
                push(&mut out, written)?;
                unresolved.push(written.to_owned());
            }
            (false, ..) => push(&mut out, written)?,
        }
        rest = &rest[at + length..];
    }
    push(&mut out, rest)?;
    Some((out, unresolved))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(text: &str, scope: &Scope) -> (String, Vec<String>) {
        expand_within(text, scope, MAX_EXPANDED).unwrap()
    }

    #[test]
    fn variables_expand_from_declared_defaults_only() {
        let scope = Scope::from([("V".to_owned(), Some("1.2.3".to_owned())), ("NONE".to_owned(), None)]);
        assert_eq!(expand("node-v${V}-$V.tgz", &scope), ("node-v1.2.3-1.2.3.tgz".to_owned(), vec![]));
        assert_eq!(
            expand("${NONE:-9}/${MISSING}", &scope),
            ("9/${MISSING}".to_owned(), vec!["${MISSING}".to_owned()])
        );
        assert_eq!(expand("$(uname -m) cost $5", &scope).0, "$(uname -m) cost $5");
    }

    #[test]
    fn an_unclosed_brace_stays_as_written_once() {
        let scope = Scope::from([("V".to_owned(), Some("1".to_owned()))]);
        assert_eq!(expand("a-$V-${V", &scope), ("a-1-${V".to_owned(), vec![]));
    }

    #[test]
    fn an_instruction_expands_within_its_limit_in_all() {
        let scope = Scope::from([("A".to_owned(), Some("x".repeat(MAX_EXPANDED / 2)))]);
        assert!(expand_within("$A$A", &scope, MAX_EXPANDED).is_some());
        assert!(expand_within("$A$A-", &scope, MAX_EXPANDED).is_none());
        let expander = Expander::new(&scope);
        assert_eq!(expander.expand("$A").0.len(), MAX_EXPANDED / 2);
        assert!(!expander.spent());
        assert_eq!(expander.expand("$A$A").0, "");
        assert!(expander.spent());
        assert_eq!(expander.expand("short").0, "", "nothing more once spent");
    }
}
