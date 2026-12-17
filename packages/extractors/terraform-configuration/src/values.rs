//! A declaration's arguments as written, with the values Projections never copies replaced.

use crate::expressions::{literal_string, text};
use hcl::edit::expr::Expression;
use hcl::edit::parser::parse_expr;
use hcl::edit::structure::{Block, Body, Structure};
use hcl::edit::visit_mut::{VisitMut, visit_expr_mut};
use projections_extractor_sdk::redaction::{template_url_without_credentials, template_without_credentials};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// What a value Projections never copies reads.
pub const SENSITIVE: &str = "(sensitive value)";

/// Whether an argument, local or variable named so holds a secret, whose value written out in full is never copied:
/// [`sensitive_name`] by default.
pub type Secret = dyn Fn(&str) -> bool;

/// A body's arguments, one line each, keyed by their path: nested blocks by
/// type and labels, always numbered by their position among the blocks of that
/// type and labels (`ingress[0].from_port`, `dynamic.ingress[0].content[0].from_port`),
/// lone or not, so adding a block after the last one leaves the others' keys
/// alone. Inserting one before, removing one from the middle or reordering them
/// shifts the later ones' numbers, since nothing else names a block. Strings
/// written out in full under a secret-sounding name (`password`, `token`, …)
/// read `(sensitive value)`.
pub fn values(body: &Body, prefix: &str, out: &mut BTreeMap<String, String>, secret: &Secret) {
    let key = |block: &Block| {
        std::iter::once(block.ident.as_str())
            .chain(block.labels.iter().map(|label| label.as_str()))
            .collect::<Vec<_>>()
            .join(".")
    };
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        match structure {
            Structure::Attribute(attribute) => {
                let name = attribute.key.as_str();
                out.insert(format!("{prefix}{name}"), written(name, &attribute.value, secret));
            }
            Structure::Block(block) => {
                let base = key(block);
                let index = seen.entry(base.clone()).or_default();
                let path = format!("{prefix}{base}[{index}]");
                *index += 1;
                if block.body.is_empty() {
                    out.insert(path, "{}".into());
                } else {
                    values(&block.body, &format!("{path}."), out, secret);
                }
            }
        }
    }
}

/// An argument's expression as written, or `(sensitive value)` for a string
/// written out in full under a `name` that holds a `secret`. A URL in it loses its
/// credentials (a module's `git::https://user:token@…` source): each string,
/// template or heredoc whose value is one URL is cleaned as one, so a space in its
/// password is removed with it, and then any other URL in the text.
pub fn written(name: &str, value: &Expression, secret: &Secret) -> String {
    if literal_string(value) && secret(name) {
        SENSITIVE.to_owned()
    } else {
        let mut value = value.clone();
        UrlStrings.visit_expr_mut(&mut value);
        template_without_credentials(&text(&value)).into_owned()
    }
}

/// Replaces each string, string template or heredoc in an expression whose value is one URL ([`single_url`]) with
/// that URL without its credentials.
struct UrlStrings;

impl VisitMut for UrlStrings {
    fn visit_expr_mut(&mut self, expr: &mut Expression) {
        let written = text(expr);
        // The value between a quoted string's quotes, or between a heredoc's opening and closing lines.
        let value = match expr {
            Expression::String(_) | Expression::StringTemplate(_) => written.get(1..written.len() - 1),
            Expression::HeredocTemplate(_) => written
                .split_once('\n')
                .and_then(|(_, rest)| rest.rsplit_once('\n'))
                .map(|(body, _)| body.trim()),
            _ => {
                visit_expr_mut(self, expr);
                return;
            }
        };
        let Some(value) = value.filter(|value| single_url(value)) else {
            return;
        };
        // Only whole interpolations and literal text go, so what's left still parses; if it somehow doesn't, the
        // running-text pass in `written` still cleans it.
        if let Cow::Owned(cleaned) = template_url_without_credentials(value)
            && let Ok(parsed) = parse_expr(&written.replacen(value, &cleaned, 1))
        {
            *expr = parsed;
        }
    }
}

/// Whether `value` is one URL: it starts with a scheme (`https:/`), maybe carried by another (`git::https:/`), and any
/// whitespace in it outside a template element is in a password (after the user information's `:`, before its `@`),
/// the one place a URL parser reads past one. Text that only starts with a link (`https://docs.example.test, or ask
/// ops@example.test`) isn't one, so its other words stay.
fn single_url(value: &str) -> bool {
    let Some(colon) = value.find(":/").into_iter().chain(value.find(":\\")).min() else {
        return false;
    };
    let scheme = &value[..colon];
    let scheme_ok =
        scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-:".contains(c));
    let Some(space) = outer_space(value) else {
        return scheme_ok;
    };
    let before = &value[..space];
    let in_password = before[before.rfind(['/', '\\']).map_or(0, |at| at + 1)..].contains(':');
    scheme_ok && in_password && outer_space(&template_url_without_credentials(value)).is_none()
}

/// Where `value`'s first whitespace outside a template element (`${ var.user }`, `%{ if … }`) is, if it has one.
fn outer_space(value: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut chars = value.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let opens = matches!(c, '$' | '%') && chars.peek().is_some_and(|(_, next)| *next == '{');
        match c {
            _ if opens => {
                chars.next();
                depth += 1;
            }
            '{' if depth > 0 => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 && c.is_whitespace() => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether an argument's name says it holds a secret (`password`, `client_secret`,
/// `auth_token`), but not one that only identifies or describes one (`kms_key_id`, `secret_name`).
pub fn sensitive_name(name: &str) -> bool {
    let key = name.to_lowercase().replace(['_', '-'], "");
    name != "key"
        && ["password", "secret", "token", "connectionstring", "sas", "credential", "key"]
            .iter()
            .any(|word| key.contains(word))
        && ![
            "id",
            "ids",
            "arn",
            "arns",
            "uri",
            "url",
            "name",
            "names",
            "source",
            "type",
            "version",
            "size",
            "length",
            "expiry",
            "vault",
            "policy",
            "policies",
            "permissions",
            "enabled",
            "count",
            "rotation",
            "usage",
            "spec",
            "algorithm",
        ]
        .iter()
        .any(|suffix| key.ends_with(suffix))
}
