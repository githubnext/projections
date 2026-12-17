//! Batches: what splits a file into statements besides semicolons, as each dialect's own tools split it. T-SQL's `GO`
//! lines end a batch, whose statements need no semicolons; Oracle's `/` ends a PL/SQL block; MySQL's `DELIMITER` sets
//! what ends a statement. A routine's or block's own semicolons don't end it.

use crate::dialect::Dialect;
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// What ends a batch rather than being SQL: T-SQL's `GO` lines, Oracle's `/` lines after a PL/SQL block, and MySQL's
/// `DELIMITER` lines and the delimiter each sets. Each is a byte range of `source`; `blocks` are the ranges in which a
/// MySQL delimiter other than `;` is in force, where a semicolon doesn't end a statement.
#[derive(Default)]
pub(crate) struct Separators {
    pub ranges: Vec<(usize, usize)>,
    pub blocks: Vec<(usize, usize)>,
}

pub(crate) fn separators(source: &str, dialect: Dialect) -> Separators {
    let mut found = Separators::default();
    let mut delimiter: Option<(String, usize)> = None;
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim();
        let start = at + (content.len() - content.trim_start().len());
        let end = start + trimmed.len();
        at += line.len();
        match dialect {
            Dialect::MsSql => {
                let mut words = trimmed.split_whitespace();
                let go = words.next().is_some_and(|w| w.eq_ignore_ascii_case("GO"));
                let count = words.next().is_none_or(|w| w.chars().all(|c| c.is_ascii_digit())) && words.next().is_none();
                if go && count {
                    found.ranges.push((start, end));
                }
            }
            Dialect::Oracle if trimmed == "/" => found.ranges.push((start, end)),
            Dialect::Mysql => {
                let upper = trimmed.to_ascii_uppercase();
                if let Some(rest) = upper.strip_prefix("DELIMITER ").map(|_| trimmed["DELIMITER ".len()..].trim()) {
                    if let Some((_, from)) = delimiter.take() {
                        found.blocks.push((from, start));
                    }
                    if rest != ";" && !rest.is_empty() {
                        delimiter = Some((rest.to_owned(), end));
                    }
                    found.ranges.push((start, end));
                } else if let Some((text, _)) = &delimiter
                    && trimmed.ends_with(text.as_str())
                {
                    found.ranges.push((end - text.len(), end));
                }
            }
            _ => {}
        }
    }
    if let Some((_, from)) = delimiter {
        found.blocks.push((from, source.len()));
    }
    found
}

/// `source` with each of `ranges` blanked, so the tokenizer never sees a separator and every token keeps its place.
pub(crate) fn masked(source: &str, ranges: &[(usize, usize)]) -> String {
    let mut text = source.to_owned();
    for (start, end) in ranges {
        let blank: String = source[*start..*end].chars().map(|c| if c == '\n' { c } else { ' ' }).collect();
        // A multibyte character becomes one space: nothing follows a separator on its line.
        text.replace_range(*start..*end, &format!("{blank:<width$}", width = end - start));
    }
    text
}

/// Whether a statement that starts with `words` is a block whose semicolons are its own, which ends only at its batch's
/// separator: a T-SQL procedure, function, trigger or view, or an Oracle PL/SQL unit or anonymous block.
pub(crate) fn block(words: &[String], dialect: Dialect) -> bool {
    const MODIFIERS: [&str; 5] = ["OR", "REPLACE", "ALTER", "EDITIONABLE", "NONEDITIONABLE"];
    let mut kept = words.iter().map(String::as_str).filter(|w| !MODIFIERS.contains(w));
    let (first, second) = (kept.next(), kept.next());
    match dialect {
        Dialect::MsSql => {
            matches!(first, Some("CREATE" | "ALTER")) && matches!(second, Some("PROC" | "PROCEDURE" | "FUNCTION" | "TRIGGER" | "VIEW"))
                || words.first().is_some_and(|w| w == "ALTER")
                    && matches!(second, Some("PROC" | "PROCEDURE" | "FUNCTION" | "TRIGGER" | "VIEW"))
        }
        Dialect::Oracle => {
            matches!(first, Some("BEGIN" | "DECLARE"))
                || first == Some("CREATE") && matches!(second, Some("PACKAGE" | "PROCEDURE" | "FUNCTION" | "TRIGGER" | "TYPE" | "LIBRARY"))
        }
        _ => false,
    }
}

/// The T-SQL statements a batch may hold without semicolons between them: a new one starts at one of these, first on
/// its line and outside parentheses.
const TSQL_STARTS: [&str; 15] = [
    "CREATE", "ALTER", "DROP", "EXEC", "EXECUTE", "INSERT", "UPDATE", "DELETE", "MERGE", "PRINT", "DECLARE", "GRANT", "USE", "IF", "SET",
];

/// What `ALTER`, `DROP` or `CREATE` acts on when it starts a new statement rather than continuing an `ALTER TABLE`'s
/// `ALTER COLUMN`, `DROP COLUMN` or `DROP CONSTRAINT`.
const TSQL_OBJECTS: [&str; 12] = [
    "TABLE",
    "VIEW",
    "INDEX",
    "PROCEDURE",
    "PROC",
    "FUNCTION",
    "TRIGGER",
    "SCHEMA",
    "TYPE",
    "SEQUENCE",
    "SYNONYM",
    "UNIQUE",
];

/// Whether `word`, followed by `next`, starts a new T-SQL statement after a chunk that starts with `words`. `SET`
/// continues an `UPDATE`; in an `ALTER TABLE`, `ALTER` and `DROP` continue it (`ALTER COLUMN`, `DROP CONSTRAINT`)
/// unless an object follows them (`ALTER TABLE`, `DROP INDEX`).
pub(crate) fn tsql_start(word: &str, next: Option<&str>, words: &[String]) -> bool {
    let first = |verbs: &[&str]| words.first().is_some_and(|w| verbs.contains(&w.as_str()));
    let alter_table = first(&["ALTER"]) && words.get(1).is_some_and(|w| w == "TABLE");
    let object = next.is_some_and(|next| TSQL_OBJECTS.contains(&next) || next == "NONCLUSTERED" || next == "CLUSTERED");
    match word {
        "SET" if first(&["UPDATE", "MERGE"]) => false,
        "ALTER" | "DROP" if alter_table => object,
        _ => TSQL_STARTS.contains(&word),
    }
}

/// The first few words of a chunk, upper-cased: enough to tell what kind of statement it is.
pub(crate) fn leading_words(tokens: &[TokenWithSpan]) -> Vec<String> {
    const LEADING: usize = 8;
    tokens
        .iter()
        .take(LEADING)
        .map_while(|token| match &token.token {
            Token::Word(word) => Some(word.value.to_ascii_uppercase()),
            _ => None,
        })
        .collect()
}

/// A word's value as the database names it: PostgreSQL folds an unquoted identifier to lower case and Oracle to upper
/// case; the other dialects keep it as written.
pub(crate) fn fold(token: &mut TokenWithSpan, dialect: Dialect) {
    if let Token::Word(word) = &mut token.token
        && word.quote_style.is_none()
    {
        match dialect {
            Dialect::Postgres => word.value = word.value.to_lowercase(),
            Dialect::Oracle => word.value = word.value.to_uppercase(),
            _ => {}
        }
    }
}
