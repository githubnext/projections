//! T-SQL the parser doesn't read into a tree the applier uses: `ALTER TABLE ... ADD CONSTRAINT <name> DEFAULT <value>
//! FOR <column>`, and the descriptions `sp_addextendedproperty` adds (its `MS_Description` property), read as
//! comments.

use super::Rules;
use super::columns::set_default;
use crate::dialect::Dialect;
use crate::schema::Schema;
use crate::script::Statement;
use crate::values::unqualified;
use serde_json::json;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

/// Applies `statement` when it is one of these; `None` for any other statement.
pub(super) fn apply(schema: &mut Schema, statement: &Statement, rules: &Rules) -> Option<bool> {
    let words = statement.words();
    match words.first().map(String::as_str) {
        Some("ALTER") if words.get(1).is_some_and(|w| w == "TABLE") => {
            default_for(schema, statement, rules).or_else(|| alter_column_type(schema, statement, rules))
        }
        Some("EXEC" | "EXECUTE") => description(schema, statement, rules),
        _ => None,
    }
}

/// A dotted name's parts from `from` up to (not including) `to`: `[dbo].[Orders]` is `Orders`.
fn name(statement: &Statement, from: usize, to: usize) -> String {
    let parts: Vec<&str> = statement.tokens.tokens[from..to]
        .iter()
        .filter_map(|token| match &token.token {
            Token::Word(word) => Some(word.value.as_str()),
            _ => None,
        })
        .collect();
    unqualified(&parts.join(".")).to_owned()
}

/// `ALTER TABLE <table> ADD [CONSTRAINT <name>] DEFAULT <value> FOR <column>`.
fn default_for(schema: &mut Schema, statement: &Statement, rules: &Rules) -> Option<bool> {
    let tokens = &statement.tokens;
    let add = tokens.find_keyword(0, tokens.len(), Keyword::ADD)?;
    let named = tokens.keyword(add + 1, Keyword::CONSTRAINT);
    let default = if named { add + 3 } else { add + 1 };
    if !tokens.keyword(default, Keyword::DEFAULT) {
        return None;
    }
    let for_ = tokens.find_keyword(default, tokens.len(), Keyword::FOR)?;
    let table = name(statement, 2, add);
    if (rules.excluded)(&table) {
        return Some(true);
    }
    let constraint = named.then(|| name(statement, add + 2, default));
    let column = name(statement, for_ + 1, (for_ + 2).min(tokens.len()));
    let text = tokens.text(default + 1, for_ - 1);
    let dialect = Dialect::MsSql.parser();
    let expr = Parser::new(&*dialect).try_with_sql(&text).ok()?.parse_expr().ok()?;
    let Some(column) = schema.table_mut(&table).and_then(|t| t.column_mut(&column)) else {
        return Some(false);
    };
    set_default(column, &expr, Some(text), constraint);
    Some(true)
}

/// `ALTER TABLE <table> ALTER COLUMN <column> <type> [NULL | NOT NULL]`, which sets the column's type and
/// nullability, when the parser doesn't read it.
fn alter_column_type(schema: &mut Schema, statement: &Statement, rules: &Rules) -> Option<bool> {
    if statement.ast.is_some() {
        return None;
    }
    let tokens = &statement.tokens;
    let alter = (2..tokens.len()).find(|&at| tokens.keyword(at, Keyword::ALTER) && tokens.keyword(at + 1, Keyword::COLUMN))?;
    let table = name(statement, 2, alter);
    if (rules.excluded)(&table) {
        return Some(true);
    }
    let column = name(statement, alter + 2, alter + 3);
    let end = (alter + 3..tokens.len())
        .find(|&at| tokens.keyword(at, Keyword::NULL) || tokens.keyword(at, Keyword::NOT) || tokens.keyword(at, Keyword::COLLATE))
        .unwrap_or(tokens.len());
    let dialect = Dialect::MsSql.parser();
    let text = tokens.text(alter + 3, end.checked_sub(1)?);
    let data_type = Parser::new(&*dialect).try_with_sql(&text).ok()?.parse_data_type().ok()?;
    let Some(column) = schema.table_mut(&table).and_then(|t| t.column_mut(&column)) else {
        return Some(false);
    };
    column.data_type = data_type;
    column.nullable = !tokens.keyword(end, Keyword::NOT);
    Some(true)
}

/// `EXEC sp_addextendedproperty @name = N'MS_Description', @value = N'...', @level0type = N'SCHEMA', @level0name =
/// N'dbo', @level1type = N'TABLE', @level1name = N'Orders'[, @level2type = N'COLUMN', @level2name = N'Total']`, with its
/// arguments named or in that order.
fn description(schema: &mut Schema, statement: &Statement, rules: &Rules) -> Option<bool> {
    const ARGUMENTS: [&str; 8] = [
        "@name",
        "@value",
        "@level0type",
        "@level0name",
        "@level1type",
        "@level1name",
        "@level2type",
        "@level2name",
    ];
    let tokens = &statement.tokens.tokens;
    let procedure = tokens
        .iter()
        .take(ARGUMENTS.len())
        .any(|token| matches!(&token.token, Token::Word(word) if word.value.eq_ignore_ascii_case("sp_addextendedproperty")));
    if !procedure {
        return None;
    }
    let mut values: [Option<String>; 8] = Default::default();
    let mut position = 0;
    let mut key: Option<usize> = None;
    for token in tokens {
        match &token.token {
            Token::Word(word) if word.value.starts_with('@') => {
                key = ARGUMENTS.iter().position(|a| a.eq_ignore_ascii_case(&word.value));
            }
            Token::NationalStringLiteral(text) | Token::SingleQuotedString(text) => {
                let at = key.take().unwrap_or(position);
                if let Some(slot) = values.get_mut(at) {
                    *slot = Some(text.clone());
                }
                position = at + 1;
            }
            _ => {}
        }
    }
    let value = |at: usize| values[at].as_deref();
    let level = |at: usize, kind: &str| value(at).is_some_and(|v| v.eq_ignore_ascii_case(kind));
    if !value(0).is_some_and(|name| name.eq_ignore_ascii_case("MS_Description")) || !(level(4, "TABLE") || level(4, "VIEW")) {
        return Some(false);
    }
    let table = match value(3) {
        Some(schema) => unqualified(&format!("{schema}.{}", value(5)?)).to_owned(),
        None => value(5)?.to_owned(),
    };
    if (rules.excluded)(&table) {
        return Some(true);
    }
    let comment = json!(value(1).unwrap_or_default());
    let Some(target) = schema.table_mut(&table) else {
        return Some(false);
    };
    match (level(6, "COLUMN"), value(7)) {
        (true, Some(column)) => match target.column_mut(column) {
            Some(column) => {
                column.options.insert("comment".into(), comment);
                Some(true)
            }
            None => Some(false),
        },
        (false, _) => {
            target.data.insert("comment".into(), comment);
            Some(true)
        }
        (true, None) => Some(false),
    }
}
