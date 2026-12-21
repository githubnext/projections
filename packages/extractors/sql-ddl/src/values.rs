//! Names and literals as SQL writes them: type names without PostgreSQL's default schema, literal defaults and
//! PostgreSQL's array literals.

use serde_json::{Map, Value, json};
use sqlparser::ast::{
    CastKind, ConstraintCharacteristics, DeferrableInitial, Expr, Ident, ObjectName, ObjectNamePart, ReferentialAction, UnaryOperator,
    Value as Literal,
};

/// A type's name without PostgreSQL's default `public` schema or SQL Server's `dbo`, as enums and the columns of their
/// types are matched. A table's, view's or index's name leaves out only its own dialect's ([`crate::names::name`]).
pub fn unqualified(name: &str) -> &str {
    name.strip_prefix("public.").or_else(|| name.strip_prefix("dbo.")).unwrap_or(name)
}

/// A type's name, unquoted and without PostgreSQL's default `public` schema: `public."Status"` is `Status`,
/// `billing.status` stays (see [`unqualified`]).
pub fn object(name: &ObjectName) -> String {
    unqualified(&joined(name)).to_owned()
}

/// A name's identifiers, unquoted, joined by dots, as a collation is named: `"C"` is `C`, `"pg_catalog"."C"` is
/// `pg_catalog.C`.
pub fn joined(name: &ObjectName) -> String {
    let parts: Vec<String> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.value.clone(),
            other => other.to_string(),
        })
        .collect();
    parts.join(".")
}

/// The line `ident` is on, or `fallback` when the parser didn't place it.
pub fn line_of(ident: &Ident, fallback: usize) -> usize {
    usize::try_from(ident.span.start.line)
        .ok()
        .filter(|line| *line > 0)
        .unwrap_or(fallback)
}

/// A referential action as SQL writes it, lower-cased: `cascade`, `set null`, `set default`, `restrict`, `no action`.
pub fn action(action: &ReferentialAction) -> &'static str {
    match action {
        ReferentialAction::Cascade => "cascade",
        ReferentialAction::SetNull => "set null",
        ReferentialAction::SetDefault => "set default",
        ReferentialAction::Restrict => "restrict",
        ReferentialAction::NoAction => "no action",
    }
}

/// A deferrable constraint's `deferrable`: `deferred` or `immediate`, as it is initially.
pub fn deferrable(characteristics: Option<&ConstraintCharacteristics>, data: &mut Map<String, Value>) {
    if let Some(characteristics) = characteristics.filter(|c| c.deferrable == Some(true)) {
        let initially = match characteristics.initially {
            Some(DeferrableInitial::Deferred) => "deferred",
            _ => "immediate",
        };
        data.insert("deferrable".into(), json!(initially));
    }
}

/// A number as JSON: an integer, a finite float, or its text.
pub fn number(text: &str) -> Value {
    if let Ok(integer) = text.parse::<i64>() {
        return json!(integer);
    }
    match text.parse::<f64>() {
        Ok(float) if float.is_finite() => json!(float),
        _ => json!(text),
    }
}

/// A literal, alone or cast once as pg_dump writes it (`'USD'::character varying`): its text and whether it was
/// quoted. Anything else is an expression.
pub fn literal(expr: &Expr) -> Option<(String, bool)> {
    match expr {
        Expr::Cast {
            kind: CastKind::DoubleColon,
            expr,
            ..
        } if matches!(**expr, Expr::Value(_)) => literal(expr),
        Expr::Value(value) => match &value.value {
            Literal::Number(n, _) => Some((n.to_string(), false)),
            Literal::SingleQuotedString(s)
            | Literal::DoubleQuotedString(s)
            | Literal::EscapedStringLiteral(s)
            | Literal::NationalStringLiteral(s) => Some((s.clone(), true)),
            _ => None,
        },
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } => literal(expr).filter(|(_, quoted)| !quoted).map(|(n, _)| (format!("-{n}"), false)),
        _ => None,
    }
}

/// A PostgreSQL array literal's elements: `{a,"b c",NULL}`, with `None` for an unquoted `NULL` (a quoted or escaped
/// one is the text `NULL`).
pub fn array(literal: &str) -> Option<Vec<Option<String>>> {
    let inner = literal.trim().strip_prefix('{')?.strip_suffix('}')?;
    if inner.is_empty() {
        return Some(vec![]);
    }
    let element = |item: String, literal: bool| (literal || !item.eq_ignore_ascii_case("NULL")).then_some(item);
    let (mut items, mut item, mut quoted, mut escaped) = (vec![], String::new(), false, false);
    // Whether the element so far was quoted or escaped anywhere.
    let mut literal = false;
    for character in inner.chars() {
        match character {
            _ if escaped => {
                item.push(character);
                escaped = false;
            }
            '\\' => (escaped, literal) = (true, true),
            '"' => (quoted, literal) = (!quoted, true),
            ',' if !quoted => items.push(element(std::mem::take(&mut item), std::mem::take(&mut literal))),
            _ => item.push(character),
        }
    }
    items.push(element(item, literal));
    Some(items)
}

/// Whether `expr` is `NULL`.
pub fn is_null(expr: &Expr) -> bool {
    matches!(expr, Expr::Value(value) if value.value == Literal::Null)
}

/// Whether `expr` is a sequence's next value, which fills a column rather than being its default: PostgreSQL's
/// `nextval(...)`, Oracle's `<sequence>.NEXTVAL` and SQL Server's `NEXT VALUE FOR <sequence>`.
pub fn is_sequence(expr: &Expr) -> bool {
    match expr {
        Expr::Function(function) => function.name.to_string().eq_ignore_ascii_case("nextval"),
        Expr::CompoundIdentifier(parts) => parts.last().is_some_and(|part| part.value.eq_ignore_ascii_case("nextval")),
        other => other.to_string().to_ascii_uppercase().starts_with("NEXT VALUE FOR "),
    }
}

/// Whether the SQL `text` names `name` as an identifier, quoted or not, in any case: not as part of a longer name
/// (`email` isn't in `email_verified`) or inside a string literal.
pub fn mentions(text: &str, name: &str) -> bool {
    let code = crate::text::code(text).to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    code.match_indices(&name).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + name.len()..].chars().next();
        before.is_none_or(|c| !word(c)) && after.is_none_or(|c| !word(c))
    })
}
