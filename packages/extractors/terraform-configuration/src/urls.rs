//! The URLs in an argument's value, without their credentials.

use crate::expressions::text;
use hcl::edit::expr::Expression;
use hcl::edit::parser::parse_expr;
use hcl::edit::visit_mut::{VisitMut, visit_expr_mut};
use projections_extractor_sdk::redaction::{
    template_element_end, template_url_without_credentials, template_value_without_credentials, template_without_credentials,
};
use std::borrow::Cow;

/// The first and last characters of Unicode's private-use area, where the stand-ins a quoted string's escapes are read
/// as while it is cleaned come from (see [`Escapes`]).
const PRIVATE_USE: std::ops::RangeInclusive<u32> = 0xE000..=0xF8FF;

/// The functions whose first argument is a format string (`format("https://%s:%s@host", …)`), whose `%` verbs the
/// other arguments fill.
const FORMATS: [&str; 2] = ["format", "formatlist"];

/// `value`, the argument `name`'s expression, as written without the credentials of any URL in it: each string,
/// template or heredoc in it is cleaned as one URL when it is one, or when `name` says it holds one
/// ([`url_argument`]), so a space in a password goes with it, and then any other URL in the text. `None` when they
/// can't be removed safely: a format string loses a `%` verb with them, so an argument would still hold them, or a
/// template no longer parses without them.
pub(crate) fn without_credentials(name: &str, value: &Expression) -> Option<String> {
    let mut value = value.clone();
    let mut strings = UrlStrings {
        known: url_argument(name),
        withheld: false,
    };
    strings.visit_expr_mut(&mut value);
    (!strings.withheld).then(|| template_without_credentials(&text(&value)).into_owned())
}

/// Whether an argument named so holds a URL whatever its value reads like: a module's `source`, or a name ending in
/// `url`, `uri` or `endpoint`.
fn url_argument(name: &str) -> bool {
    let name = name.to_lowercase();
    name == "source" || ["url", "uri", "endpoint"].iter().any(|end| name.ends_with(end))
}

/// Replaces each string, string template or heredoc in an expression with its value without credentials. Strings
/// inside one, such as a function's argument in an interpolation, are cleaned first.
struct UrlStrings {
    /// Whether the expression visited next is the argument's own value and the argument holds a URL.
    known: bool,
    /// Whether the value can't be shown safely without its credentials.
    withheld: bool,
}

impl VisitMut for UrlStrings {
    fn visit_expr_mut(&mut self, expr: &mut Expression) {
        // Only the argument's own value is known to be a URL, not what it holds.
        let known = std::mem::take(&mut self.known);
        let format = format_string(expr);
        visit_expr_mut(self, expr);
        if let Some(before) = format
            && verbs(&before) != verbs(&format_string(expr).unwrap_or_default())
        {
            self.withheld = true;
        }
        if matches!(
            expr,
            Expression::String(_) | Expression::StringTemplate(_) | Expression::HeredocTemplate(_)
        ) {
            self.clean(expr, known);
        }
    }
}

impl UrlStrings {
    /// Cleans `expr`, a string, template or heredoc, as one URL when `known`, else as a value that may be one.
    fn clean(&mut self, expr: &mut Expression, known: bool) {
        let written = text(expr);
        let heredoc = matches!(expr, Expression::HeredocTemplate(_));
        // The value between a quoted string's quotes, or between a heredoc's opening and closing lines.
        let value = if heredoc {
            written
                .split_once('\n')
                .and_then(|(_, rest)| rest.rsplit_once('\n'))
                .map(|(body, _)| body.trim())
        } else {
            written.get(1..written.len() - 1)
        };
        let Some(value) = value else {
            return;
        };
        // A quoted string's escapes are read as what they stand for, so an escaped quote in a password never passes
        // for the end of an authority; a heredoc has none.
        let escapes = (!heredoc).then(|| Escapes::for_text(value));
        let view = escapes.map_or_else(|| value.to_owned(), |escapes| escapes.read(value));
        // Every URL in it is cleaned here, nested ones (`?mirror=https://%s@…`) included, so a `format()` string's
        // verbs are counted after all its credentials are gone.
        let cleaned = if known {
            match template_url_without_credentials(&view) {
                Cow::Borrowed(_) => template_without_credentials(&view),
                Cow::Owned(url) => Cow::Owned(template_without_credentials(&url).into_owned()),
            }
        } else {
            template_value_without_credentials(&view)
        };
        let Cow::Owned(cleaned) = cleaned else {
            return;
        };
        let cleaned = escapes.map_or_else(|| cleaned.clone(), |escapes| escapes.write(&cleaned));
        match parse_expr(&written.replacen(value, &cleaned, 1)) {
            Ok(parsed) => *expr = parsed,
            Err(_) => self.withheld = true,
        }
    }
}

/// The format string a `format` or `formatlist` call writes, as written, if `expr` is one.
fn format_string(expr: &Expression) -> Option<String> {
    let Expression::FuncCall(call) = expr else {
        return None;
    };
    let named = call.name.namespace.is_empty() && FORMATS.contains(&call.name.name.as_str());
    named.then(|| call.args.get(0).map(text)).flatten()
}

/// How many `%` a format string has outside template elements (`%{ … }`): its verbs, and `%%`, which is unchanged.
fn verbs(format: &str) -> usize {
    format.matches('%').count() - format.matches("%{").count()
}

/// The stand-ins a quoted string's escapes are read as while it is cleaned: `\"` as `quote`, and the backslash of any
/// other escape (`\n`) as `other`, private-use characters the string doesn't hold, so it is written back exactly.
#[derive(Clone, Copy)]
struct Escapes {
    quote: char,
    other: char,
}

impl Escapes {
    fn for_text(text: &str) -> Self {
        let mut free = PRIVATE_USE.filter_map(char::from_u32).filter(|c| !text.contains(*c));
        let (quote, other) = (free.next(), free.next());
        Escapes {
            quote: quote.expect("a private-use character the text doesn't hold"),
            other: other.expect("a second private-use character the text doesn't hold"),
        }
    }

    /// `text`, as HCL quotes it, with `\\` read as a backslash and the other escapes as the stand-ins, none of which
    /// ends a URL's authority. A template element (`${ f("a\\") }`) is HCL source, kept as written.
    fn read(self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            if let Some(end) = verbatim(text, at) {
                out.push_str(&text[at..end]);
                at = end;
                continue;
            }
            at += c.len_utf8();
            if c != '\\' {
                out.push(c);
                continue;
            }
            let next = text[at..].chars().next();
            at += next.map_or(0, char::len_utf8);
            match next {
                Some('\\') => out.push('\\'),
                Some('"') => out.push(self.quote),
                // What web URL parsers ignore in a URL, read as itself so a scheme holding one is still seen.
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(next) => out.extend([self.other, next]),
                None => out.push(self.other),
            }
        }
        out
    }

    /// [`Escapes::read`]'s text written back as HCL quotes it, its template elements as they are.
    fn write(self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            if let Some(end) = verbatim(text, at) {
                out.push_str(&text[at..end]);
                at = end;
                continue;
            }
            at += c.len_utf8();
            match c {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                c if c == self.quote => out.push_str("\\\""),
                c if c == self.other => out.push('\\'),
                c => out.push(c),
            }
        }
        out
    }
}

/// Where the HCL source that starts at `at` and stays as written ends, if any does: a template element, or an opener
/// written as literal text (`$${`), which a backslash never escapes.
fn verbatim(text: &str, at: usize) -> Option<usize> {
    let rest = &text[at..];
    if rest.starts_with("$${") || rest.starts_with("%%{") {
        return Some(at + "$${".len());
    }
    template_element_end(text, at)
}
