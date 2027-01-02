//! The runner's globs built from what a repository writes (a definition's scope, build outputs, prepare keys, relevance
//! hints and configuration globs, and the `repository.declaredScope` a request carries): the `globset` crate with
//! `literal_separator`, `*` and `?` within a path segment and `**` across them.
//!
//! globset 0.4.22 refuses, as it parses, a glob whose alternatives (`{a,b}`) nest 101 deep, past 100, empty groups
//! included; and globset writes a glob as a regular expression, and when that expression nests deeper than its regex
//! parser takes, globset 0.4.21 panics as it compiles a single glob's matcher, rather than failing. So these check a
//! glob before globset parses it, and again before it compiles: [`glob`] and [`matcher`] refuse one that nests too
//! deep, and [`or_literal`] takes it as the path it names, which only that path matches. The runner holds globset
//! 0.4.22's limit whichever version it builds with, so its answers don't change when it takes that version.

use anyhow::{Result, bail};
use globset::{Glob, GlobBuilder, GlobMatcher};

/// The deepest that alternatives (`{a,b}`) may nest in a glob: globset 0.4.22 refuses, as it parses, one whose groups
/// nest 101 deep. Every group counts, as globset counts them, even one whose branches write nothing (`{}`, `{,}`); a `{`
/// within a class or escaped is a literal. Every extractor SDK's port of the runner's scope globs holds the same limit,
/// and the `scope-globs` conformance cases check it.
pub const MAX_ALTERNATES_DEPTH: usize = 100;

/// The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A class,
/// a repetition or a sequence inside alternatives nests a level more, so a glob within [`MAX_ALTERNATES_DEPTH`] can still
/// nest past this one (`{a{a{…},b},b}` does at 84 groups). Every extractor SDK's port of the runner's scope globs counts
/// the depth globset's expression would nest as it parses a glob and holds the same limit, and the `scope-globs`
/// conformance cases check it.
const MAX_EXPRESSION_NESTING: u32 = 250;

/// `glob` as the runner builds it, or why it can't: its alternatives nest deeper than [`MAX_ALTERNATES_DEPTH`], it
/// doesn't parse, or its regular expression nests deeper than globset's regex parser takes.
pub fn glob(glob: &str) -> Result<Glob> {
    if let Some(reason) = alternates_too_deep(glob)? {
        bail!("the glob {glob} nests too deep to match: {reason}");
    }
    let built = parsed(glob)?;
    if let Some(reason) = expression_too_deep(&built) {
        bail!("the glob {glob} nests too deep to match: {reason}");
    }
    Ok(built)
}

/// `glob` as a matcher, or `None` when [`glob`] can't build it.
pub fn matcher(glob: &str) -> Option<GlobMatcher> {
    self::glob(glob).ok().map(|glob| glob.compile_matcher())
}

/// `glob` as [`glob`] builds it, else, when it nests too deep, the path it names, which only that path matches. A glob
/// within the limits that doesn't parse is still an error.
pub fn or_literal(glob: &str) -> Result<Glob> {
    if alternates_too_deep(glob)?.is_some() {
        return Ok(parsed(&globset::escape(glob))?);
    }
    let built = parsed(glob)?;
    if expression_too_deep(&built).is_none() {
        Ok(built)
    } else {
        Ok(parsed(&globset::escape(glob))?)
    }
}

fn parsed(glob: &str) -> Result<Glob, globset::Error> {
    GlobBuilder::new(glob).literal_separator(true).build()
}

/// Why `glob`'s alternatives nest past the depth every SDK holds, which globset 0.4.22 doesn't parse; `None` when they
/// don't. globset reads a glob from the start and stops at its first error, so a glob that fails to parse before its
/// alternatives nest too deep (`[z-a]{{…}}`) is that error: the part before the group past the limit, with the groups
/// open there closed, is parsed first.
fn alternates_too_deep(glob: &str) -> Result<Option<String>, globset::Error> {
    let (depth, past) = alternates_depth(glob);
    let Some(past) = past else { return Ok(None) };
    parsed(&format!("{}{}", &glob[..past], "}".repeat(MAX_ALTERNATES_DEPTH)))?;
    Ok(Some(format!(
        "its alternatives nest {depth} deep, and may nest {MAX_ALTERNATES_DEPTH} deep at most"
    )))
}

/// Why globset can't compile `glob`'s matcher without panicking; `None` when it can.
fn expression_too_deep(glob: &Glob) -> Option<String> {
    let parsed = regex_syntax::ParserBuilder::new()
        .utf8(false)
        .dot_matches_new_line(true)
        .nest_limit(MAX_EXPRESSION_NESTING)
        .build()
        .parse(glob.regex());
    parsed.err().map(|_| {
        format!(
            "the regular expression it matches with would nest past {MAX_EXPRESSION_NESTING} levels, the most its \
             parser takes (a sequence, class or `*` inside alternatives nests a level more)"
        )
    })
}

/// How deep the alternatives in `glob` nest, counting every group, as globset reads it from the start: `{` within a
/// class (`[{]`) or escaped (`\{`, where `\` escapes) is a literal, and a `}` that closes no group ends the count, where
/// globset stops parsing. With it, the byte offset of the `{` that opens the first group past [`MAX_ALTERNATES_DEPTH`],
/// if any.
fn alternates_depth(glob: &str) -> (usize, Option<usize>) {
    let escapes = !std::path::is_separator('\\');
    let mut open: usize = 0;
    let mut deepest = 0;
    let mut past = None;
    let mut characters = glob.chars();
    loop {
        let offset = glob.len() - characters.as_str().len();
        let Some(character) = characters.next() else { break };
        match character {
            '{' => {
                open += 1;
                deepest = deepest.max(open);
                if open > MAX_ALTERNATES_DEPTH && past.is_none() {
                    past = Some(offset);
                }
            }
            '}' => {
                let Some(outer) = open.checked_sub(1) else { break };
                open = outer;
            }
            '[' => skip_class(&mut characters),
            '\\' if escapes => {
                characters.next();
            }
            _ => {}
        }
    }
    (deepest, past)
}

/// Moves `characters` past a class's members and its closing `]`, as globset reads them: after an optional `!` or `^`,
/// its first member may be `]`.
fn skip_class(characters: &mut std::str::Chars<'_>) {
    let mut rest = characters.clone();
    let first = match rest.next() {
        Some('!' | '^') => rest.next(),
        first => first,
    };
    if first.is_some() {
        rest.by_ref().find(|&character| character == ']');
    }
    *characters = rest;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depth(glob: &str) -> usize {
        alternates_depth(glob).0
    }

    /// `x` inside `depth` groups that each also hold `a`: `{a,{a,…{a,x}…}}`.
    fn nested(depth: usize) -> String {
        format!("{}x{}", "{a,".repeat(depth), "}".repeat(depth))
    }

    /// `x` after `depth` nested groups that write nothing: `{{…}}x`.
    fn empty(depth: usize) -> String {
        format!("{}{}x", "{".repeat(depth), "}".repeat(depth))
    }

    #[test]
    fn alternatives_nested_past_the_limit_match_only_the_path_they_name() {
        let deepest = nested(MAX_ALTERNATES_DEPTH);
        let matcher = super::matcher(&deepest).expect("a glob at the limit compiles");
        assert!(matcher.is_match("a") && matcher.is_match("x") && !matcher.is_match("y"));
        assert!(or_literal(&deepest).expect("it parses").compile_matcher().is_match("x"));

        let past = nested(MAX_ALTERNATES_DEPTH + 1);
        assert!(super::matcher(&past).is_none());
        assert!(glob(&past).is_err());
        let literal = or_literal(&past).expect("it parses").compile_matcher();
        assert!(literal.is_match(&past) && !literal.is_match("a") && !literal.is_match("x"));
        // A glob that doesn't parse is still an error.
        assert!(or_literal("broken/[a").is_err());
    }

    #[test]
    fn a_glob_that_fails_to_parse_before_it_nests_too_deep_is_that_error() {
        // globset reads from the start: an invalid range before the alternatives is the error, not their depth.
        let early = format!("[z-a]/{}", nested(MAX_ALTERNATES_DEPTH + 1));
        assert!(or_literal(&early).is_err());
        let error = glob(&early).unwrap_err().to_string();
        assert!(!error.contains("nests too deep"), "{error}");
        // After the group past the limit, globset never reaches it, so the glob names only the path it is.
        let late = format!("{}/[z-a]", nested(MAX_ALTERNATES_DEPTH + 1));
        assert!(or_literal(&late).expect("it names its path").compile_matcher().is_match(&late));
        assert!(glob(&late).unwrap_err().to_string().contains("nests too deep"));
    }

    #[test]
    fn every_group_counts() {
        assert_eq!(depth(&nested(3)), 3);
        // Groups that write nothing count too, as globset counts them.
        assert_eq!(depth(&empty(400)), 400);
        assert!(super::matcher(&empty(MAX_ALTERNATES_DEPTH)).expect("at the limit").is_match("x"));
        assert!(super::matcher(&empty(MAX_ALTERNATES_DEPTH + 1)).is_none());
        let literal = or_literal(&empty(MAX_ALTERNATES_DEPTH + 1)).expect("it parses").compile_matcher();
        assert!(literal.is_match(empty(MAX_ALTERNATES_DEPTH + 1)) && !literal.is_match("x"));
        assert_eq!(depth("{a,{}}"), 2);
        assert_eq!(depth("{a}{b}"), 1);
        // Braces in a class, or escaped, are literals.
        assert_eq!(depth("[{]{a,[]{}]}"), 1);
        assert_eq!(depth("[!{]x"), 0);
        if !std::path::is_separator('\\') {
            assert_eq!(depth(r"\{{a}"), 1);
        }
        // A `}` that closes no group ends the count, where globset stops parsing.
        assert_eq!(depth(&format!("}}{}", "{".repeat(200))), 0);
    }

    #[test]
    fn a_glob_whose_expression_nests_too_deep_never_reaches_globset_s_compiler() {
        // Each group also nests a sequence: within the alternatives' limit, past the expression's.
        let glob = format!("{}x{}", "{a".repeat(84), ",b}".repeat(84));
        assert!(depth(&glob) <= MAX_ALTERNATES_DEPTH);
        assert!(super::matcher(&glob).is_none());
        // Each refusal says which limit it passed.
        let error = super::glob(&glob).unwrap_err().to_string();
        assert!(error.contains("past 250 levels"), "{error}");
        let error = super::glob(&nested(MAX_ALTERNATES_DEPTH + 1)).unwrap_err().to_string();
        assert!(error.contains("nest 101 deep, and may nest 100 deep at most"), "{error}");
        assert!(super::matcher(&format!("{}x{}", "{a".repeat(83), ",b}".repeat(83))).is_some());
    }
}
