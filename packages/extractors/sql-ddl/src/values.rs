//! Names and literals as SQL writes them: object names without PostgreSQL's default schema, literal defaults and
//! PostgreSQL's array literals.

use serde_json::{Map, Value, json};
use sqlparser::ast::{
    CastKind, ConstraintCharacteristics, DeferrableInitial, Expr, Ident, ObjectName, ObjectNamePart, ReferentialAction, UnaryOperator,
    Value as Literal,
};

/// A name without PostgreSQL's default `public` schema.
pub fn unqualified(name: &str) -> &str {
    name.strip_prefix("public.").unwrap_or(name)
}

/// A table, type or index name, unquoted and without PostgreSQL's default `public` schema: `public."Status"` is
/// `Status`, `billing.invoices` stays.
pub fn object(name: &ObjectName) -> String {
    let parts: Vec<String> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.value.clone(),
            other => other.to_string(),
        })
        .collect();
    unqualified(&parts.join(".")).to_owned()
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

/// Whether `expr` is a sequence's next value, `nextval(...)`, which fills a column rather than being its default.
pub fn is_sequence(expr: &Expr) -> bool {
    matches!(expr, Expr::Function(function) if function.name.to_string().eq_ignore_ascii_case("nextval"))
}
