//! SQL column types and defaults as the Rails types and values
//! `bin/rails db:schema:dump` would write for them.

use super::object;
use super::text::code;
use serde_json::{Map, Value, json};
use sqlparser::ast::{ArrayElemTypeDef, CastKind, DataType, Expr, UnaryOperator, Value as Literal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Postgres,
    Mysql,
    Sqlite,
}

impl Engine {
    /// The database a dump is from, by what only its own dump tool writes.
    pub fn of(source: &str) -> Self {
        // Outside comments and strings, where a backtick or `::` is only text.
        let code = code(source);
        if code.contains("pg_catalog") {
            Engine::Postgres
        } else if code.contains('`') || code.contains("ENGINE=") {
            Engine::Mysql
        } else if code.contains("::") {
            Engine::Postgres
        } else if code.contains("AUTOINCREMENT") || code.contains("sqlite_") || code.contains("IF NOT EXISTS \"") {
            Engine::Sqlite
        } else {
            Engine::Postgres
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Engine::Postgres => "postgresql",
            Engine::Mysql => "mysql",
            Engine::Sqlite => "sqlite",
        }
    }
}

/// A name without PostgreSQL's default `public` schema.
pub fn unqualified(name: &str) -> &str {
    name.strip_prefix("public.").unwrap_or(name)
}

fn number(text: &str) -> Value {
    if let Ok(integer) = text.parse::<i64>() {
        return json!(integer);
    }
    match text.parse::<f64>() {
        Ok(float) if float.is_finite() => json!(float),
        _ => json!(text),
    }
}

/// A user-defined type's name (an array's, its element's), unquoted as `CREATE TYPE`'s name is: `public."Status"`
/// is `Status`.
fn custom(data_type: &DataType) -> Option<String> {
    match data_type {
        DataType::Custom(name, _) => Some(object(name)),
        DataType::Array(
            ArrayElemTypeDef::AngleBracket(element)
            | ArrayElemTypeDef::SquareBracket(element, _)
            | ArrayElemTypeDef::Parenthesis(element)
            | ArrayElemTypeDef::ParenthesisNotNull(element)
            | ArrayElemTypeDef::Qualified(element, _),
        ) => custom(element),
        _ => None,
    }
}

/// A column's Rails type and the options that size it (`limit`,
/// `precision`, `scale`, `array`, `unsigned`, `size`, `enum_type`).
pub fn rails_type(data_type: &DataType, engine: Engine, enums: &[String]) -> (String, Map<String, Value>) {
    let mut written = data_type.to_string();
    let mut options = Map::new();
    while let Some(element) = written.strip_suffix("[]") {
        written = element.to_owned();
        options.insert("array".into(), json!(true));
    }
    let name = unqualified(written.trim());
    if let Some(declared) = custom(data_type).filter(|custom| enums.contains(custom)) {
        options.insert("enum_type".into(), json!(declared));
        return ("enum".into(), options);
    }
    // `TIMESTAMP(6) WITHOUT TIME ZONE`: the words `timestamp without time zone` and the arguments `6`.
    let (words, args) = match (name.find('('), name.rfind(')')) {
        (Some(open), Some(close)) if open < close => (
            format!("{} {}", &name[..open], &name[close + 1..]),
            name[open + 1..close].split(',').map(|a| a.trim().to_owned()).collect::<Vec<_>>(),
        ),
        _ => (name.to_owned(), vec![]),
    };
    let mut words: Vec<String> = words.split_whitespace().map(str::to_ascii_lowercase).collect();
    if let Some(at) = words.iter().position(|w| w == "unsigned") {
        words.remove(at);
        options.insert("unsigned".into(), json!(true));
    }
    let base = words.join(" ");
    let arg = |at: usize| args.get(at).map(|a| number(a));
    let mut sized = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            options.insert(key.into(), value);
        }
    };
    let mysql = engine == Engine::Mysql;
    let rails = match base.as_str() {
        "character varying" | "varchar" | "nvarchar" | "character" | "char" | "bpchar" | "nchar" => {
            // MySQL's 255 is Rails' own default, which the dumper leaves out.
            sized("limit", arg(0).filter(|limit| !(mysql && *limit == json!(255))));
            "string"
        }
        "text" | "clob" => "text",
        "tinytext" | "mediumtext" | "longtext" => {
            sized("size", Some(json!(base.trim_end_matches("text"))));
            "text"
        }
        "integer" | "int" | "int4" => "integer",
        "smallint" | "int2" => {
            sized("limit", Some(json!(2)));
            "integer"
        }
        "mediumint" => {
            sized("limit", Some(json!(3)));
            "integer"
        }
        "tinyint" if mysql && args == ["1"] => "boolean",
        "tinyint" => {
            sized("limit", Some(json!(1)));
            "integer"
        }
        "bigint" | "int8" => "bigint",
        "serial" | "serial4" => "serial",
        "bigserial" | "serial8" => "bigserial",
        "numeric" | "decimal" | "dec" => {
            sized("precision", arg(0));
            sized("scale", arg(1));
            "decimal"
        }
        "double" if mysql => {
            sized("limit", Some(json!(53)));
            "float"
        }
        "double precision" | "double" | "float8" | "float" => "float",
        "real" | "float4" => {
            sized("limit", Some(json!(24)));
            "float"
        }
        "boolean" | "bool" => "boolean",
        "date" => "date",
        "time" | "time without time zone" => {
            sized("precision", arg(0));
            "time"
        }
        "time with time zone" | "timetz" => {
            sized("precision", arg(0));
            "timetz"
        }
        "timestamp" if mysql => {
            sized("precision", arg(0));
            "timestamp"
        }
        "timestamp" | "timestamp without time zone" | "datetime" => {
            sized("precision", arg(0));
            "datetime"
        }
        "timestamp with time zone" | "timestamptz" => {
            sized("precision", arg(0));
            "timestamptz"
        }
        "bytea" | "blob" => "binary",
        "varbinary" | "binary" => {
            sized("limit", arg(0));
            "binary"
        }
        "tinyblob" | "mediumblob" | "longblob" => {
            sized("size", Some(json!(base.trim_end_matches("blob"))));
            "binary"
        }
        "bit" => {
            sized("limit", arg(0));
            "bit"
        }
        "bit varying" | "varbit" => {
            sized("limit", arg(0));
            "bit_varying"
        }
        "interval" => {
            sized("precision", arg(0));
            "interval"
        }
        "json" | "jsonb" | "uuid" | "citext" | "inet" | "cidr" | "macaddr" | "macaddr8" | "hstore" | "xml" | "tsvector" | "tsquery"
        | "point" | "line" | "lseg" | "box" | "path" | "polygon" | "circle" | "money" | "ltree" | "oid" | "int4range" | "int8range"
        | "numrange" | "tsrange" | "tstzrange" | "daterange" | "year" => base.as_str(),
        // Any other type (PostGIS's `geometry(Point,4326)`, MySQL's `enum(...)`) as written.
        _ => return (name.to_owned(), options),
    };
    (rails.to_owned(), options)
}

/// A column default.
pub enum Default {
    None,
    /// A sequence's next value or an auto-increment: no default of its own.
    Sequence,
    Value(Value),
}

/// A PostgreSQL array literal's elements: `{a,"b c",NULL}`, with `None` for an unquoted `NULL` (a quoted or
/// escaped one is the text `NULL`).
fn array(literal: &str) -> Option<Vec<Option<String>>> {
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

/// A literal as the Rails type reads it.
fn typed(literal: &str, rails_type: &str) -> Value {
    match rails_type {
        "integer" | "bigint" | "serial" | "bigserial" => number(literal),
        "float" => match literal.parse::<f64>() {
            Ok(float) if float.is_finite() => json!(float),
            _ => json!(literal),
        },
        // BigDecimal#to_s: `0` reads as "0.0".
        "decimal" if !literal.contains(['.', 'e', 'E']) && literal.parse::<i64>().is_ok() => json!(format!("{literal}.0")),
        "boolean" => match literal.to_ascii_lowercase().as_str() {
            "t" | "true" | "1" | "y" | "yes" | "on" => json!(true),
            "f" | "false" | "0" | "n" | "no" | "off" => json!(false),
            _ => json!(literal),
        },
        "json" | "jsonb" => serde_json::from_str(literal).unwrap_or_else(|_| json!(literal)),
        _ => json!(literal),
    }
}

/// A literal default, alone or cast once as pg_dump writes it (`'USD'::character varying`):
/// its text and whether it was quoted. Rails reads anything else as an expression.
fn literal(expr: &Expr) -> Option<(String, bool)> {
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

/// A default as schema.rb writes it: a literal as its column's type reads it,
/// and any other expression as `{"sql": ...}`, the dump's text, as a lambda's.
pub fn default(expr: &Expr, text: Option<String>, rails_type: &str, is_array: bool) -> Default {
    if let Expr::Value(value) = expr {
        match value.value {
            Literal::Null => return Default::None,
            Literal::Boolean(b) => return Default::Value(json!(b)),
            _ => {}
        }
    }
    if matches!(expr, Expr::Function(function) if function.name.to_string().eq_ignore_ascii_case("nextval")) {
        return Default::Sequence;
    }
    match literal(expr) {
        Some((text, true)) if is_array => match array(&text) {
            Some(items) => Default::Value(Value::Array(
                items
                    .iter()
                    .map(|item| item.as_deref().map_or(Value::Null, |item| typed(item, rails_type)))
                    .collect(),
            )),
            None => Default::Value(json!(text)),
        },
        Some((text, _)) => Default::Value(typed(&text, rails_type)),
        None => Default::Value(json!({"sql": text.unwrap_or_else(|| expr.to_string())})),
    }
}
