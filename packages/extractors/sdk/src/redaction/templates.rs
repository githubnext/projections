//! Template elements (`${…}`, `%{…}`) in a template language's text, read whole while its URLs are cleaned.

use std::borrow::Cow;

/// The opening of a template interpolation or directive (`${var.user}`, `%{ if … }`), which a template language such
/// as HCL can write in a URL. Read as one ([`super::template_without_credentials`]), it runs to its closing brace,
/// whatever it holds, so it never ends an authority, and an `@` in it never ends user information.
pub(super) const TEMPLATES: [&str; 2] = ["${", "%{"];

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
        if TEMPLATES.iter().any(|open| text[at..].starts_with(open))
            && let Some(end) = template_end(text, at)
        {
            out.extend(std::iter::repeat_n('x', end - at));
            at = end;
            continue;
        }
        out.push(c);
        at += c.len_utf8();
    }
    Cow::Owned(out)
}

/// The end of the template interpolation or directive that opens at `start`: just after its closing brace, or `None`
/// when it never closes, so it is plain text. A brace in a quoted string in it (`${replace(var.a, "}", "")}`) doesn't
/// count.
pub(super) fn template_end(text: &str, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut comment: Option<&str> = None;
    for (offset, c) in text[start..].char_indices() {
        // An HCL comment in an element (`# …`, `// …` to the line's end, `/* … */`) holds no braces that count.
        if let Some(end) = comment {
            if text[..start + offset + c.len_utf8()].ends_with(end) {
                comment = None;
            }
            continue;
        }
        if quoted {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
            continue;
        }
        let rest = &text[start + offset..];
        if depth > 0 && (c == '#' || rest.starts_with("//")) {
            comment = Some("\n");
            continue;
        }
        if depth > 0 && rest.starts_with("/*") {
            comment = Some("*/");
            continue;
        }
        match c {
            '"' => quoted = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(start + offset + 1);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::template_end;

    #[test]
    fn a_brace_in_a_comment_never_ends_an_element() {
        for text in ["${ var.a # } /\n}x", "${ var.a // } /\n}x", "${ var.a /* } / */ }x"] {
            assert_eq!(template_end(text, 0), Some(text.len() - 1), "{text:?}");
        }
    }
}
