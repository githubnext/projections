//! Member access: `.` and its null-conditional form `?.`, read alike. `?.` makes the same call `.` does on a receiver
//! that isn't `null` and skips one that is, so what `connector?.WithParentRelationship(group)` does is decided by what
//! `connector` may be (a `null` alternative of it makes no call), not by which operator reaches the call. C# also reads
//! `?` and `.` written apart, as a chain broken across lines does (`AddProject<…>("api")?` then
//! `.WithParentRelationship(group)`).

use crate::lexer::{Kind, Token};

/// Member access.
const MEMBER: &str = ".";
/// Null-conditional member access, written together.
const NULL_CONDITIONAL: &str = "?.";
/// The `?` of a null-conditional member access written apart from its `.`.
const NULL_CONDITIONAL_APART: &str = "?";

/// When a member access starts at `at` (`.`, `?.`, or `?` and then `.`), the index of the member's name after it.
/// A `?` only starts one when a `.` and then a name follow, so a conditional's `?` (`c ? .5 : 1`) doesn't.
pub(crate) fn member_access(tokens: &[Token], at: usize) -> Option<usize> {
    let token = tokens.get(at)?;
    if token.is(MEMBER) || token.is(NULL_CONDITIONAL) {
        return Some(at + 1);
    }
    let apart = token.is(NULL_CONDITIONAL_APART)
        && tokens.get(at + 1).is_some_and(|t| t.is(MEMBER))
        && tokens.get(at + 2).is_some_and(|t| t.kind == Kind::Ident);
    apart.then_some(at + 2)
}

#[cfg(test)]
mod tests {
    use super::member_access;
    use crate::lexer::lex;

    /// Where each token of `source` starts a member access, the token its name is.
    fn accesses(source: &str) -> Vec<(String, String)> {
        let tokens = lex(source);
        (0..tokens.len())
            .filter_map(|at| member_access(&tokens, at).map(|name| (tokens[at].text.clone(), tokens[name].text.clone())))
            .collect()
    }

    #[test]
    fn null_conditional_access_is_member_access() {
        let pair = |operator: &str, name: &str| (operator.to_owned(), name.to_owned());
        assert_eq!(accesses("a.B()"), [pair(".", "B")]);
        assert_eq!(accesses("a?.B()"), [pair("?.", "B")]);
        // Written apart, its `?` starts it and its `.` does too: a caller reads on from the name either gives.
        assert_eq!(accesses("a?\n    .B()"), [pair("?", "B"), pair(".", "B")]);
        // A conditional's `?` isn't one, nor is a nullable type's.
        assert!(!accesses("c ? .5 : 1").iter().any(|(operator, _)| operator == "?"));
        assert!(accesses("IResourceBuilder<ProjectResource>? api").is_empty());
    }
}
