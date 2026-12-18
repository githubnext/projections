//! Template elements (`${…}`, `%{…}`) in a template language's text, read whole while its URLs are cleaned.

use std::borrow::Cow;

/// The opening of a template interpolation or directive (`${var.user}`, `%{ if … }`), which a template language such
/// as HCL can write in a URL. Read as one ([`super::template_without_credentials`]), it runs to its closing brace,
/// whatever it holds, so it never ends an authority, and an `@` in it never ends user information.
const TEMPLATES: [&str; 2] = ["${", "%{"];

/// How HCL writes a template opener as literal text (`$${`, `%%{`): it opens no element.
const ESCAPED: [&str; 2] = ["$${", "%%{"];

/// What starts at an offset of a template language's text.
pub(super) enum Piece {
    /// A template element, which ends at the offset given.
    Element(usize),
    /// An opener written as literal text (`$${`), which ends at the offset given.
    Literal(usize),
}

/// The template element or literal opener that starts at `at` in `text`, if one does.
pub(super) fn piece(text: &str, at: usize) -> Option<Piece> {
    let rest = &text[at..];
    if let Some(escaped) = ESCAPED.iter().find(|escaped| rest.starts_with(*escaped)) {
        return Some(Piece::Literal(at + escaped.len()));
    }
    template_end(text, at).map(Piece::Element)
}

/// `text` with each template element in it (`${ split("/", var.user) }`), when it is read for them, written over with
/// as many `x`s as it has bytes, so what an element holds (a `/`, a `:`, a space) never passes for a URL's own, and
/// offsets into it are offsets into `text`.
pub(super) fn masked(text: &str, templates: bool) -> Cow<'_, str> {
    if !templates || !TEMPLATES.iter().any(|open| text.contains(open)) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        match piece(text, at) {
            Some(Piece::Element(end)) => {
                out.extend(std::iter::repeat_n('x', end - at));
                at = end;
            }
            Some(Piece::Literal(end)) => {
                out.push_str(&text[at..end]);
                at = end;
            }
            None => {
                out.push(c);
                at += c.len_utf8();
            }
        }
    }
    Cow::Owned(out)
}

/// Where the reading is in an element: in an expression, with how many braces are open, or in a quoted string.
enum Context {
    Expression(usize),
    Quoted,
}

/// The end of the template interpolation or directive that opens at `start`: just after its closing brace, or `None`
/// when none opens there or it never closes, so it is plain text. A brace in a quoted string in it
/// (`${replace(var.a, "}", "")}`) or in a comment doesn't count, and an element nested in such a string is read whole.
pub(super) fn template_end(text: &str, start: usize) -> Option<usize> {
    let open = TEMPLATES.iter().find(|open| text[start..].starts_with(*open))?;
    let mut stack = vec![Context::Expression(1)];
    let mut at = start + open.len();
    // The end of an HCL comment the reading is in (`# …` and `// …` to the line's end, `/* … */`).
    let mut comment: Option<&str> = None;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if let Some(end) = comment {
            if rest.starts_with(end) {
                comment = None;
                at += end.len();
            } else {
                at += c.len_utf8();
            }
            continue;
        }
        let top = stack.len() - 1;
        if let Context::Quoted = stack[top] {
            if c == '\\' {
                at += c.len_utf8();
                at += text[at..].chars().next().map_or(0, char::len_utf8);
            } else if let Some(escaped) = ESCAPED.iter().find(|escaped| rest.starts_with(*escaped)) {
                at += escaped.len();
            } else if let Some(open) = TEMPLATES.iter().find(|open| rest.starts_with(*open)) {
                stack.push(Context::Expression(1));
                at += open.len();
            } else {
                if c == '"' {
                    stack.pop();
                }
                at += c.len_utf8();
            }
            continue;
        }
        if c == '#' || rest.starts_with("//") {
            comment = Some("\n");
        } else if rest.starts_with("/*") {
            comment = Some("*/");
            at += 1;
        } else if c == '"' {
            stack.push(Context::Quoted);
        } else if let Context::Expression(depth) = &mut stack[top] {
            match c {
                '{' => *depth += 1,
                '}' => {
                    *depth -= 1;
                    if *depth == 0 {
                        stack.pop();
                        if stack.is_empty() {
                            return Some(at + 1);
                        }
                    }
                }
                _ => {}
            }
        }
        at += c.len_utf8();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Piece, piece, template_end};

    #[test]
    fn a_brace_in_a_comment_never_ends_an_element() {
        for text in ["${ var.a # } /\n}x", "${ var.a // } /\n}x", "${ var.a /* } / */ }x"] {
            assert_eq!(template_end(text, 0), Some(text.len() - 1), "{text:?}");
        }
    }

    #[test]
    fn an_element_in_a_quoted_string_is_read_whole() {
        let text = r#"${ f("${ g("}") }/x") }@"#;
        assert_eq!(template_end(text, 0), Some(text.len() - 1));
    }

    #[test]
    fn an_escaped_opener_is_literal_text() {
        assert!(matches!(piece("$${a}", 0), Some(Piece::Literal(3))));
        assert!(matches!(piece("%%{a}", 0), Some(Piece::Literal(3))));
        let text = r#"${ "$${" }x"#;
        assert_eq!(template_end(text, 0), Some(text.len() - 1));
    }
}
