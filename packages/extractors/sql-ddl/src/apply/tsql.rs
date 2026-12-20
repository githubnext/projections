//! T-SQL the parser doesn't read into a tree the applier uses: `ALTER TABLE ... ADD CONSTRAINT <name> DEFAULT <value>
//! FOR <column>`, and the descriptions `sp_addextendedproperty` adds (its `MS_Description` property), read as
//! comments.

use super::Rules;
use super::columns::set_default;
use crate::dialect::Dialect;
use crate::names;
use crate::schema::Schema;
use crate::script::Statement;
use serde_json::json;
use sqlparser::ast::Ident;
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

/// The identifiers from `from` up to (not including) `to`: `[dbo].[Orders]` is `dbo` and `Orders`, `[dbo.x]` one
/// identifier.
fn identifiers(statement: &Statement, from: usize, to: usize) -> Vec<Ident> {
    statement.tokens.tokens[from..to.min(statement.tokens.len())]
        .iter()
        .filter_map(|token| match &token.token {
            Token::Word(word) => Some(word.to_ident(token.span)),
            _ => None,
        })
        .collect()
}

/// A table's name from `from` up to (not including) `to`, as SQL Server names it: `[dbo].[Orders]` is `Orders`.
fn name(statement: &Statement, from: usize, to: usize) -> String {
    names::of(Dialect::MsSql, &identifiers(statement, from, to))
}

/// The one identifier at `at`, a column's or a constraint's name, whole: `[dbo.x]` is `dbo.x`.
fn identifier(statement: &Statement, at: usize) -> Option<String> {
    identifiers(statement, at, at + 1).pop().map(|ident| ident.value)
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
    let constraint = named.then(|| identifier(statement, add + 2)).flatten();
    let column = identifier(statement, for_ + 1)?;
    // Only `WITH VALUES` may follow the column: another operation isn't read, so the statement isn't.
    let rest = for_ + 2;
    let with_values = tokens.keyword(rest, Keyword::WITH) && tokens.keyword(rest + 1, Keyword::VALUES) && rest + 2 == tokens.len();
    if rest < tokens.len() && !with_values {
        return Some(false);
    }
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
    let column = identifier(statement, alter + 2)?;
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
    // Each a name of its own, a dot in it included.
    let parts: Vec<Ident> = [value(3), Some(value(5)?)]
        .into_iter()
        .flatten()
        .map(|part| Ident::with_quote('[', part))
        .collect();
    let table = names::of(Dialect::MsSql, &parts);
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
