//! A cheap check for a computed global prefix, which `projections explore` makes without Node (`nestjs-routes` reads
//! routes with its TypeScript library, in Node): a `setGlobalPrefix(`
//! member call, outside comments and string and template literals, whose first argument isn't a string literal (or a
//! template literal without substitutions) on its own. It reads the text, not the program, so it can't tell which
//! object the call is on: NestJS's own `setGlobalPrefix(prefix) { this.config.setGlobalPrefix(prefix) }`, which
//! configures no application, counts as computed too.

/// The method whose computed argument needs `inputs.globalPrefix`.
const METHOD: &str = "setGlobalPrefix";

/// What a character of the source is in, as the check reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum In {
    Code,
    LineComment,
    BlockComment,
    /// A string or template literal, closed by this quote.
    Literal(char),
}

/// Whether `source` holds a `setGlobalPrefix(` member call, in code, whose first argument isn't a lone literal.
pub(super) fn computed_global_prefix(source: &str) -> bool {
    let chars: Vec<char> = source.chars().collect();
    let mut state = In::Code;
    let mut at = 0;
    while at < chars.len() {
        let (c, next) = (chars[at], chars.get(at + 1).copied());
        match state {
            In::LineComment if c == '\n' => state = In::Code,
            In::BlockComment if c == '*' && next == Some('/') => {
                state = In::Code;
                at += 1;
            }
            In::Literal(_) if c == '\\' => at += 1,
            In::Literal(quote) if c == quote => state = In::Code,
            In::Code if c == '/' && next == Some('/') => state = In::LineComment,
            In::Code if c == '/' && next == Some('*') => state = In::BlockComment,
            In::Code if matches!(c, '\'' | '"' | '`') => state = In::Literal(c),
            In::Code if called(&chars, at) => {
                if !literal_argument(&chars, at + METHOD.len()) {
                    return true;
                }
                at += METHOD.len() - 1;
            }
            _ => {}
        }
        at += 1;
    }
    false
}

/// Whether `setGlobalPrefix` starts at `at` as a member's name: after a `.`, and not part of a longer name.
fn called(chars: &[char], at: usize) -> bool {
    let name: Vec<char> = METHOD.chars().collect();
    let identifier = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '$');
    chars.get(at..at + name.len()) == Some(&name[..])
        && at > 0
        && chars[at - 1] == '.'
        && !chars.get(at + name.len()).is_some_and(identifier)
}

/// Whether the call whose method's name ends at `from` has a string literal (or a template literal without
/// substitutions) as its whole first argument: a `,` or `)` follows it. False for a call that isn't one (no `(`).
fn literal_argument(chars: &[char], from: usize) -> bool {
    let skip = |mut at: usize| {
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        at
    };
    let open = skip(from);
    if chars.get(open) != Some(&'(') {
        return true;
    }
    let start = skip(open + 1);
    let Some(&quote) = chars.get(start).filter(|c| matches!(c, '\'' | '"' | '`')) else {
        return false;
    };
    let mut at = start + 1;
    while let Some(&c) = chars.get(at) {
        match c {
            '\\' => at += 1,
            '$' if quote == '`' && chars.get(at + 1) == Some(&'{') => return false,
            c if c == quote => return matches!(chars.get(skip(at + 1)), Some(',' | ')')),
            _ => {}
        }
        at += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::computed_global_prefix;

    #[test]
    fn a_prefix_that_isn_t_a_lone_literal_is_computed() {
        for (source, computed) in [
            ("app.setGlobalPrefix(config.get('prefix'), {exclude: ['/']})", true),
            ("app.setGlobalPrefix('api' + suffix)", true),
            ("app.setGlobalPrefix(`api/${version}`)", true),
            ("app?.setGlobalPrefix(prefix)", true),
            ("app.setGlobalPrefix('api', {exclude: ['/']})", false),
            ("app.setGlobalPrefix( `api` )", false),
            ("app.setGlobalPrefix(\"api\\\"s\")", false),
            (
                "// app.setGlobalPrefix(config.value)\nconst text = 'app.setGlobalPrefix(value)'",
                false,
            ),
            (
                "/* app.setGlobalPrefix(value) */ const text = `app.setGlobalPrefix(${value})`",
                false,
            ),
            ("app.setGlobalPrefixes(prefix); setGlobalPrefix(prefix)", false),
        ] {
            assert_eq!(computed_global_prefix(source), computed, "{source}");
        }
    }

    #[test]
    fn nest_s_own_forwarding_call_counts_as_computed() {
        // The check reads text, not which object a call is on: NestJS's implementation of the method, forwarding it to
        // its configuration, reads as a computed prefix.
        let framework = "export class NestApplication {\n  setGlobalPrefix(prefix: string): this {\n    this.config.setGlobalPrefix(prefix);\n    return this;\n  }\n}\n";
        assert!(computed_global_prefix(framework));
    }
}
