//! SQL column types and defaults as the Rails types and values
//! `bin/rails db:schema:dump` would write for them.

use projections_extractor_sql_ddl::Dialect;
use projections_extractor_sql_ddl::sqlparser::ast::{ArrayElemTypeDef, DataType, Expr, Value as Literal};
use projections_extractor_sql_ddl::values::{array, is_sequence, literal, number, object, unqualified};
use serde_json::{Map, Value, json};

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
pub fn rails_type(data_type: &DataType, engine: Dialect, enums: &[String]) -> (String, Map<String, Value>) {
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
    let mysql = engine == Dialect::Mysql;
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
    if is_sequence(expr) {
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
