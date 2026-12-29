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
    // The last character of code before `at`, past whitespace and comments: a member's name follows a `.`, wherever
    // the line breaks.
    let mut previous = None;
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
            In::Literal(quote) if c == quote => {
                state = In::Code;
                previous = Some(quote);
            }
            In::Code if c == '/' && next == Some('/') => state = In::LineComment,
            In::Code if c == '/' && next == Some('*') => state = In::BlockComment,
            // A regular expression's body is no code: a quote in it (`/"/`) opens no string.
            In::Code if c == '/' && regex_may_start(&chars, at, previous) => {
                if let Some(end) = regex_end(&chars, at) {
                    at = end;
                }
                previous = Some(')');
            }
            In::Code if matches!(c, '\'' | '"' | '`') => state = In::Literal(c),
            In::Code if previous == Some('.') && called(&chars, at) => {
                if !literal_argument(&chars, at + METHOD.len()) {
                    return true;
                }
                at += METHOD.len() - 1;
                previous = METHOD.chars().last();
            }
            In::Code if !c.is_whitespace() => previous = Some(c),
            _ => {}
        }
        at += 1;
    }
    false
}

/// The words after which an expression, so a regular expression, may start.
const EXPRESSION_KEYWORDS: [&str; 14] = [
    "return",
    "typeof",
    "case",
    "do",
    "else",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "yield",
    "await",
    "instanceof",
];

/// Whether a `/` at `at`, after the code character `previous`, starts a regular expression rather than dividing: at
/// the start, after an operator or an opening bracket, or after a keyword such as `return`.
fn regex_may_start(chars: &[char], at: usize, previous: Option<char>) -> bool {
    let identifier = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    match previous {
        None => true,
        Some(c) if "(,=:[!&|?{};+-*%<>~^".contains(c) => true,
        Some(c) if identifier(c) => {
            let mut end = at;
            while end > 0 && chars[end - 1].is_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && identifier(chars[start - 1]) {
                start -= 1;
            }
            let word: String = chars[start..end].iter().collect();
            EXPRESSION_KEYWORDS.contains(&word.as_str())
        }
        Some(_) => false,
    }
}

/// Where the regular expression starting with the `/` at `at` ends, its flags included: its closing `/`, outside an
/// escape and a `[…]` class, on the same line. `None` when none closes it there, so the `/` divides after all.
fn regex_end(chars: &[char], at: usize) -> Option<usize> {
    let mut index = at + 1;
    let mut class = false;
    while let Some(&c) = chars.get(index) {
        match c {
            '\n' | '\r' => return None,
            '\\' => index += 1,
            '[' => class = true,
            ']' => class = false,
            '/' if !class => {
                while chars.get(index + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
                    index += 1;
                }
                return Some(index);
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Whether `setGlobalPrefix` starts at `at`, and isn't part of a longer name.
fn called(chars: &[char], at: usize) -> bool {
    let name: Vec<char> = METHOD.chars().collect();
    let identifier = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '$');
    chars.get(at..at + name.len()) == Some(&name[..]) && !chars.get(at + name.len()).is_some_and(identifier)
}

/// Where the code from `at` on starts, past whitespace and line and block comments.
fn past_trivia(chars: &[char], mut at: usize) -> usize {
    loop {
        match (chars.get(at), chars.get(at + 1)) {
            (Some(c), _) if c.is_whitespace() => at += 1,
            (Some('/'), Some('/')) => {
                while chars.get(at).is_some_and(|&c| c != '\n') {
                    at += 1;
                }
            }
            (Some('/'), Some('*')) => {
                at += 2;
                while at < chars.len() && !(chars[at] == '*' && chars.get(at + 1) == Some(&'/')) {
                    at += 1;
                }
                at += 2;
            }
            _ => return at,
        }
    }
}

/// Whether the call whose method's name ends at `from` has a string literal (or a template literal without
/// substitutions) as its whole first argument: a `,` or `)` follows it, past comments. False for a call that isn't one
/// (no `(`).
fn literal_argument(chars: &[char], from: usize) -> bool {
    let open = past_trivia(chars, from);
    if chars.get(open) != Some(&'(') {
        return true;
    }
    let start = past_trivia(chars, open + 1);
    let Some(&quote) = chars.get(start).filter(|c| matches!(c, '\'' | '"' | '`')) else {
        return false;
    };
    let mut at = start + 1;
    while let Some(&c) = chars.get(at) {
        match c {
            '\\' => at += 1,
            '$' if quote == '`' && chars.get(at + 1) == Some(&'{') => return false,
            c if c == quote => return matches!(chars.get(past_trivia(chars, at + 1)), Some(',' | ')')),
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
            // Whitespace, line breaks and comments around the member's dot and inside the call are trivia.
            ("app. setGlobalPrefix(process.env.PREFIX)", true),
            ("app\n  .setGlobalPrefix(process.env.PREFIX)", true),
            ("app /* the app */ . /* its prefix */ setGlobalPrefix(prefix)", true),
            ("app.setGlobalPrefix /* prefix */ (prefix)", true),
            ("app.setGlobalPrefix(// the prefix\n  prefix)", true),
            ("app.setGlobalPrefix(/* prefix */ 'api')", false),
            ("app.setGlobalPrefix('api' /* prefix */)", false),
            ("app.setGlobalPrefix(\n  // the prefix\n  'api', // and none excluded\n)", false),
            ("'a.' + setGlobalPrefix(prefix)", false),
            // A regular expression's quote opens no string, and a division is no regular expression.
            ("const quote = /\"/; app.setGlobalPrefix(process.env.PREFIX);", true),
            ("const quote = /'[\"/]'/g; app.setGlobalPrefix(process.env.PREFIX);", true),
            ("function f() { return /`/.test(x) } app.setGlobalPrefix(prefix)", true),
            ("const half = total / 2; const s = 'app.setGlobalPrefix(prefix)'; x / 3", false),
            ("const half = a / b; app.setGlobalPrefix('api')", false),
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
