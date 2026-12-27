//! Variable expansion, from the defaults a Containerfile declares and nothing else, bounded: what one instruction's
//! expansions give is at most [`MAX_EXPANDED`] bytes, so `ARG A="${A}${A}"` repeated can't exhaust memory; and what a
//! whole file's add is at most [`MAX_FILE_EXPANDED`] bytes, so `ENV B=$A` repeated, line after line, can't either.

use std::cell::Cell;
use std::collections::BTreeMap;

/// What the variables in scope expand to: `None` for one declared without a default.
pub(crate) type Scope = BTreeMap<String, Option<String>>;

/// The most the expansions of one instruction may give, in bytes. Past it, the instruction is skipped with a warning
/// naming its line.
pub const MAX_EXPANDED: usize = 64 * 1024;

/// The most the expansions of one file's instructions may add to their text in all, in bytes, the `ENV` a stage
/// copies from the one it is built on included. Past it, each instruction that would add more is skipped with a
/// warning naming its line.
pub const MAX_FILE_EXPANDED: usize = 64 * MAX_EXPANDED;

/// What is left of one file's [`MAX_FILE_EXPANDED`] bytes.
pub(crate) struct Budget {
    left: Cell<usize>,
}

impl Budget {
    pub(crate) fn new() -> Self {
        Budget {
            left: Cell::new(MAX_FILE_EXPANDED),
        }
    }

    /// Takes `bytes`, if that many are left.
    pub(crate) fn take(&self, bytes: usize) -> bool {
        let left = self.left.get();
        (bytes <= left).then(|| self.left.set(left - bytes)).is_some()
    }
}

/// Expands one instruction's text from `scope`, within [`MAX_EXPANDED`] bytes in all and what is left of its file's
/// [`Budget`].
pub(crate) struct Expander<'s> {
    scope: &'s Scope,
    file: &'s Budget,
    left: Cell<usize>,
    spent: Cell<Option<&'static str>>,
}

impl<'s> Expander<'s> {
    pub(crate) fn new(scope: &'s Scope, file: &'s Budget) -> Self {
        Expander {
            scope,
            file,
            left: Cell::new(MAX_EXPANDED),
            spent: Cell::new(None),
        }
    }

    /// `text` expanded, and the variables it couldn't expand; nothing once the instruction's expansions are past a
    /// limit ([`Expander::spent`]).
    pub(crate) fn expand(&self, text: &str) -> (String, Vec<String>) {
        if self.spent.get().is_some() {
            return (String::new(), vec![]);
        }
        // The file pays for what expanding adds to the text, which is already read: its own length always fits.
        let file = text.len().saturating_add(self.file.left.get());
        match expand_within(text, self.scope, self.left.get().min(file)) {
            Some((out, unresolved)) => {
                self.left.set(self.left.get() - out.len());
                self.file.take(out.len().saturating_sub(text.len()));
                (out, unresolved)
            }
            None => {
                self.spent.set(Some(if file < self.left.get() { "file" } else { "instruction" }));
                (String::new(), vec![])
            }
        }
    }

    /// Why the instruction's expansions are incomplete, if they went past a limit: as a skipped note says it, after
    /// "the RUN on line 4, ".
    pub(crate) fn spent(&self) -> Option<String> {
        self.spent.get().map(|limit| match limit {
            "file" => format!("whose variables expand past the {MAX_FILE_EXPANDED} bytes a file's may expand to in all"),
            _ => format!("whose variables expand past {MAX_EXPANDED} bytes"),
        })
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
        let budget = Budget::new();
        let expander = Expander::new(&scope, &budget);
        assert_eq!(expander.expand("$A").0.len(), MAX_EXPANDED / 2);
        assert!(expander.spent().is_none());
        assert_eq!(expander.expand("$A$A").0, "");
        assert!(expander.spent().unwrap().contains(&format!("past {MAX_EXPANDED} bytes")));
        assert_eq!(expander.expand("short").0, "", "nothing more once spent");
    }

    #[test]
    fn a_file_expands_within_its_limit_in_all() {
        let scope = Scope::from([("A".to_owned(), Some("x".repeat(MAX_EXPANDED / 2)))]);
        let budget = Budget::new();
        for _ in 0..MAX_FILE_EXPANDED / (MAX_EXPANDED / 2) {
            let expander = Expander::new(&scope, &budget);
            assert_eq!(expander.expand("$A").0.len(), MAX_EXPANDED / 2);
        }
        let expander = Expander::new(&scope, &budget);
        assert_eq!(expander.expand("$A").0, "");
        let why = expander.spent().unwrap();
        assert!(why.contains(&format!("{MAX_FILE_EXPANDED} bytes a file's")), "{why}");
        assert_eq!(
            Expander::new(&scope, &budget).expand("short").0,
            "short",
            "what is literal still fits"
        );
        assert!(!budget.take(MAX_EXPANDED));
    }
}
