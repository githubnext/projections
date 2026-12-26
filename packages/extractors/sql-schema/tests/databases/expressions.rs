//! Expressions (checks, defaults, generated columns, index predicates and expressions) as both sides compare them:
//! parsed, then printed with every operation in parentheses, so grouping that changes the meaning stays and grouping
//! that doesn't (PostgreSQL's parentheses around each operation it deparses) goes. PostgreSQL's casts to a type without
//! modifiers are dropped ([`coercion`]), PostgreSQL's `x = ANY (ARRAY[...])` is `x IN (...)` and its `x >= a AND x <= b`
//! stands for `BETWEEN`, a quoted number is the number, and names are lower-cased; a string (`'renamed'`) stays apart
//! from a name (`"renamed"`). Text that doesn't parse falls back to [`loose`].

use crate::facts::{loose, postgres_type};
use crate::shape::Engine;
use projections_extractor_sql_ddl::sqlparser::ast::{
    BinaryOperator, DataType, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, InTarget, UnaryOperator, Value,
};
use projections_extractor_sql_ddl::sqlparser::dialect::{Dialect, PostgreSqlDialect, SQLiteDialect};
use projections_extractor_sql_ddl::sqlparser::parser::Parser;
use projections_extractor_sql_ddl::sqlparser::tokenizer::Token;

/// One expression, compared.
pub fn canonical(text: &str, engine: Engine) -> String {
    let dialect: Box<dyn Dialect> = match engine {
        Engine::Postgres => Box::new(PostgreSqlDialect {}),
        Engine::Sqlite => Box::new(SQLiteDialect {}),
    };
    let parsed = Parser::new(dialect.as_ref()).try_with_sql(text).and_then(|mut parser| {
        let expression = parser.parse_expr()?;
        match parser.peek_token().token {
            Token::EOF => Ok(Some(expression)),
            _ => Ok(None),
        }
    });
    match parsed {
        Ok(Some(expression)) => print(&expression, engine),
        _ => loose(text, engine),
    }
}

/// An index's column list (`lower(email), id`), each item compared.
pub fn canonical_list(text: &str, engine: Engine) -> String {
    split_top_level(text)
        .iter()
        .map(|item| {
            let (expression, order) = ordering(item);
            format!("{}{order}", canonical(expression, engine))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// An index item's expression and its order, as both sides compare it: ` desc` when descending, and where its NULLs
/// go only when that isn't the direction's own (last ascending, first descending). `(a - b) DESC NULLS FIRST` is
/// `(a - b)` and ` desc`.
fn ordering(item: &str) -> (&str, String) {
    let mut rest = item.trim();
    let mut strip = |word: &str| {
        let upper = rest.to_ascii_uppercase();
        let found = upper.ends_with(word) && upper[..upper.len() - word.len()].ends_with(char::is_whitespace);
        if found {
            rest = rest[..rest.len() - word.len()].trim_end();
        }
        found
    };
    let nulls = match (strip("FIRST"), strip("LAST")) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    };
    if nulls.is_some() {
        strip("NULLS");
    }
    let descending = strip("DESC");
    if !descending {
        strip("ASC");
    }
    let nulls_first = nulls.unwrap_or(descending);
    let mut order = String::new();
    if descending {
        order.push_str(" desc");
    }
    if nulls_first != descending {
        order.push_str(if nulls_first { " nulls first" } else { " nulls last" });
    }
    (rest, order)
}

/// `text` split at its commas outside parentheses, brackets (`ARRAY[a, b]`) and quotes.
fn split_top_level(text: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let (mut depth, mut quote, mut start) = (0usize, None::<char>, 0);
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                items.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    items.push(text[start..].trim());
    items
}

fn name(ident: &Ident) -> String {
    ident.value.to_lowercase()
}

/// Whether a cast in `engine` is a coercion PostgreSQL adds as it deparses (`(status)::text`, `'a'::character
/// varying`, `ARRAY[...]::text[]`), which is dropped: a cast to a type without modifiers. One with modifiers
/// (`::char(1)`, `::numeric(5,2)`) can change the value, so it stays and is compared, as does every cast in SQLite
/// (`CAST('1' AS INTEGER)` is an integer, `'1'` text). An explicit cast without modifiers (`::integer`) is taken for a
/// coercion too, so a model that loses one isn't caught.
fn coercion(data_type: &DataType, engine: Engine) -> bool {
    engine == Engine::Postgres && !data_type.to_string().contains('(')
}

/// `expression` without the parentheses around it, or the coercions ([`coercion`]).
fn bare(expression: &Expr, engine: Engine) -> &Expr {
    match expression {
        Expr::Nested(inner) => bare(inner, engine),
        Expr::Cast { expr, data_type, .. } if coercion(data_type, engine) => bare(expr, engine),
        other => other,
    }
}

fn binary(left: &str, op: &str, right: &str) -> String {
    format!("({left} {op} {right})")
}

fn print(expression: &Expr, engine: Engine) -> String {
    match expression {
        Expr::Nested(_) => print(bare(expression, engine), engine),
        Expr::Cast { expr, data_type, .. } if coercion(data_type, engine) => print(bare(expression, engine), engine),
        Expr::Cast { expr, data_type, .. } => {
            let data_type = match engine {
                Engine::Postgres => postgres_type(&data_type.to_string()),
                Engine::Sqlite => data_type.to_string().to_lowercase(),
            };
            format!("cast({} as {data_type})", print(expr, engine))
        }
        Expr::Array(array) => {
            let items: Vec<String> = array.elem.iter().map(|item| print(item, engine)).collect();
            format!("array[{}]", items.join(", "))
        }
        Expr::Identifier(ident) => name(ident),
        Expr::CompoundIdentifier(parts) => parts.iter().map(name).collect::<Vec<_>>().join("."),
        Expr::Value(value) => literal(&value.value, engine),
        Expr::BinaryOp { left, op, right } => binary(&print(left, engine), &op.to_string().to_lowercase(), &print(right, engine)),
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } if matches!(bare(expr, engine), Expr::Value(_)) => {
            format!("-{}", print(expr, engine))
        }
        Expr::UnaryOp { op, expr } => format!("({} {})", op.to_string().to_lowercase(), print(expr, engine)),
        Expr::IsNull(inner) => format!("({} is null)", print(inner, engine)),
        Expr::IsNotNull(inner) => format!("({} is not null)", print(inner, engine)),
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated,
            ..
        } => in_list(expr, list, *negated, engine),
        Expr::AnyOp {
            left,
            compare_op: BinaryOperator::Eq,
            right,
            ..
        } => match bare(right, engine) {
            Expr::Array(array) => in_list(left, &array.elem, false, engine),
            _ => fallback(expression),
        },
        Expr::AllOp {
            left,
            compare_op: BinaryOperator::NotEq,
            right,
        } => match bare(right, engine) {
            Expr::Array(array) => in_list(left, &array.elem, true, engine),
            _ => fallback(expression),
        },
        // As PostgreSQL stores it.
        Expr::Between { expr, negated, low, high } => {
            let (value, low, high) = (print(expr, engine), print(low, engine), print(high, engine));
            match negated {
                false => binary(&binary(&value, ">=", &low), "and", &binary(&value, "<=", &high)),
                true => binary(&binary(&value, "<", &low), "or", &binary(&value, ">", &high)),
            }
        }
        Expr::Function(function) => {
            let function_name = function.name.to_string().to_lowercase().replace('"', "");
            match &function.args {
                FunctionArguments::None => function_name,
                FunctionArguments::List(list) => {
                    let arguments: Vec<String> = list
                        .args
                        .iter()
                        .map(|argument| match argument {
                            FunctionArg::Unnamed(FunctionArgExpr::Expr(inner)) => print(inner, engine),
                            other => loose(&other.to_string(), engine),
                        })
                        .collect();
                    format!("{function_name}({})", arguments.join(", "))
                }
                FunctionArguments::Subquery(_) => fallback(expression),
            }
        }
        _ => fallback(expression),
    }
}

fn in_list(expression: &Expr, list: &[Expr], negated: bool, engine: Engine) -> String {
    let items: Vec<String> = list.iter().map(|item| print(item, engine)).collect();
    let not = if negated { "not " } else { "" };
    format!("({} {not}in ({}))", print(expression, engine), items.join(", "))
}

fn literal(value: &Value, engine: Engine) -> String {
    match value {
        Value::Number(number, _) => number.to_string(),
        // PostgreSQL quotes a negative number it casts (`'-1'::integer`); in SQLite, `'1'` is text and `1` an integer.
        Value::SingleQuotedString(text) if engine == Engine::Postgres && text.parse::<f64>().is_ok() => text.clone(),
        Value::SingleQuotedString(text) => format!("'{}'", text.replace('\'', "''")),
        Value::Boolean(flag) => flag.to_string(),
        Value::Null => "null".to_owned(),
        other => other.to_string(),
    }
}

/// An expression [`print`] doesn't take apart (`CASE`, say), as sqlparser writes it but for case outside strings: its
/// parentheses stay, since dropping them could make two that group differently compare the same, and so does every
/// string's spacing.
fn fallback(expression: &Expr) -> String {
    let mut out = String::new();
    let mut quoted = false;
    for c in expression.to_string().chars() {
        if c == '\'' {
            quoted = !quoted;
        }
        match quoted {
            true => out.push(c),
            false => out.extend(c.to_lowercase()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &str, b: &str) {
        assert_eq!(canonical(a, Engine::Postgres), canonical(b, Engine::Postgres), "{a} and {b}");
    }

    #[test]
    fn expressions_compare_across_how_postgresql_deparses_them() {
        same("((total_cents >= 0))", "total_cents >= 0");
        same("((a > 0) AND (b > 0))", "a > 0 AND b > 0");
        same(
            "((status)::text = ANY ((ARRAY['a'::character varying, 'b'::character varying])::text[]))",
            "status IN ('a', 'b')",
        );
        same("((n >= 1) AND (n <= 5))", "n BETWEEN 1 AND 5");
        same("'-1'::integer", "-1");
        same("'It''s'::text", "'It''s'");
        same("CURRENT_TIMESTAMP", "current_timestamp");
        same("length((code)::character(1))", "length(code::char(1))");
        assert_eq!(
            canonical_list("ARRAY[a, b]", Engine::Postgres),
            canonical_list("(ARRAY[a, b])", Engine::Postgres)
        );
    }

    #[test]
    fn grouping_and_strings_still_count() {
        let postgres = |text| canonical(text, Engine::Postgres);
        assert_ne!(postgres("(a OR b) AND c"), postgres("a OR (b AND c)"));
        assert_ne!(postgres("a - (b - c)"), postgres("a - b - c"));
        assert_ne!(postgres("length(code::char(1))"), postgres("length(code::text)"));
        assert_ne!(
            postgres("CASE WHEN (a OR b) AND c THEN 1 ELSE 0 END"),
            postgres("CASE WHEN a OR (b AND c) THEN 1 ELSE 0 END")
        );
        assert_ne!(
            postgres("CASE WHEN x > 0 THEN 'a  b' ELSE '' END"),
            postgres("CASE WHEN x > 0 THEN 'a b' ELSE '' END")
        );
        let sqlite = |text| canonical(text, Engine::Sqlite);
        assert_ne!(sqlite("\"renamed\" > 0"), sqlite("'renamed' > 0"));
        assert_ne!(sqlite("typeof('1')"), sqlite("typeof(1)"));
        assert_ne!(sqlite("typeof(CAST('1' AS INTEGER))"), sqlite("typeof('1')"));
    }

    #[test]
    fn an_index_s_items_compare_one_by_one_with_their_order() {
        let list = |text| canonical_list(text, Engine::Postgres);
        assert_ne!(list("(a - (b - c)) DESC"), list("(a - b - c) DESC"));
        assert_eq!(list("lower(email) DESC"), list("lower((email)::text) DESC NULLS FIRST"));
        assert_ne!(list("lower(email) DESC"), list("lower(email) DESC NULLS LAST"));
        assert_eq!(list("lower(email)"), list("lower(email) ASC NULLS LAST"));
    }

    #[test]
    fn an_index_s_items_compare_one_by_one() {
        assert_eq!(
            canonical_list("lower((email)::text), id", Engine::Postgres),
            canonical_list("lower(email), id", Engine::Postgres)
        );
    }
}
