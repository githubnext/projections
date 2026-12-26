//! The shared database `naming` section: how an ORM names the tables and columns it derives from names in code, for
//! the database built-ins whose ORM has a naming layer (GORM's `NamingStrategy`, a JPA physical naming strategy,
//! Drizzle's `casing`). It applies only to the names the ORM derives, never to a name the schema states (`TableName()`,
//! `@Table(name)`, `@@map`), and after the ORM's own default:
//!
//! ```json
//! {"naming": {"tables": {"prefix": "shop_"}, "columns": {"case": "snake"}}}
//! ```
//!
//! A rule is `prefix`, `suffix` and `case` (`snake`, `camel` or `pascal`, applied to the ORM's name before the prefix
//! and suffix). A name these can't give is a stage in the team's own extractor, in its own language.

use crate::constants::{CAMEL, CASE, COLUMNS, MAX_NAME_LENGTH, NAME, PASCAL, PREFIX, SNAKE, SUFFIX, TABLES};
use crate::{Problems, only, pointer, removed};
use serde_json::Value;

/// A case a naming rule puts a name in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Case {
    /// `order_line`.
    Snake,
    /// `orderLine`.
    Camel,
    /// `OrderLine`.
    Pascal,
}

impl Case {
    fn read(name: &str) -> Option<Case> {
        match name {
            SNAKE => Some(Case::Snake),
            CAMEL => Some(Case::Camel),
            PASCAL => Some(Case::Pascal),
            _ => None,
        }
    }

    /// `name` in this case. Words are split at `_`, `-`, spaces and case changes, and a run of capitals is one word
    /// (`HTTPServer` is `http` and `server`); digits stay with the word before them.
    pub fn apply(self, name: &str) -> String {
        let words = words(name);
        match self {
            Case::Snake => words.join("_"),
            Case::Camel => words
                .iter()
                .enumerate()
                .map(|(index, word)| if index == 0 { word.clone() } else { capitalized(word) })
                .collect(),
            Case::Pascal => words.iter().map(|word| capitalized(word)).collect(),
        }
    }
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `name`'s words, lowercase.
fn words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    for (index, &c) in chars.iter().enumerate() {
        if matches!(c, '_' | '-' | ' ') {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        let previous = index.checked_sub(1).map(|at| chars[at]);
        let next = chars.get(index + 1).copied();
        let lower_before = previous.is_some_and(|p| p.is_lowercase() || p.is_numeric());
        let acronym_ends = previous.is_some_and(char::is_uppercase) && next.is_some_and(char::is_lowercase);
        if c.is_uppercase() && !word.is_empty() && (lower_before || acronym_ends) {
            words.push(std::mem::take(&mut word));
        }
        word.extend(c.to_lowercase());
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// How a table or column the ORM names is named: the ORM's name, in `case` if one is given, between `prefix` and
/// `suffix`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    pub prefix: String,
    pub suffix: String,
    pub case: Option<Case>,
}

impl Rule {
    /// Checks a rule made by hand as [`read`] checks a definition's: its prefix and suffix each text of at most
    /// [`MAX_NAME_LENGTH`] characters. Each problem is at `at`, the rule's pointer.
    pub fn check(&self, at: &str) -> Result<(), Problems> {
        let mut problems = Problems::default();
        for (key, text) in [(PREFIX, &self.prefix), (SUFFIX, &self.suffix)] {
            if !affix(text) {
                problems.push(&pointer(at, key), affix_problem());
            }
        }
        problems.or(())
    }

    /// The name of what is `name` by the ORM's default.
    pub fn apply(&self, name: &str) -> String {
        let named = self.case.map_or_else(|| name.to_owned(), |case| case.apply(name));
        format!("{}{named}{}", self.prefix, self.suffix)
    }
}

/// A built-in's `naming`: a rule for the tables and one for the columns its ORM names, each optional.
#[derive(Default)]
pub struct Naming {
    pub tables: Option<Rule>,
    pub columns: Option<Rule>,
}

/// What a built-in's `naming` may name: the rules it applies (`tables`, `columns`), and, for each it doesn't, why.
pub struct Targets<'a> {
    pub read: &'a [&'a str],
    pub unread: &'a [crate::Unread<'a>],
}

/// Every rule: tables and columns.
pub const ALL: Targets<'static> = Targets {
    read: &[TABLES, COLUMNS],
    unread: &[],
};

/// Reads the `naming` section at `at`, whose rules may name `targets`. Every problem is pushed, naming where.
pub fn read(value: &Value, at: &str, targets: &Targets, problems: &mut Problems) -> Naming {
    let Some(sections) = value.as_object() else {
        problems.push(at, format!("Expected an object with `{TABLES}`, `{COLUMNS}` or both"));
        return Naming::default();
    };
    for unread in targets.unread.iter().filter(|unread| sections.contains_key(unread.section)) {
        problems.push(&pointer(at, unread.section), unread.reason);
    }
    let known: Vec<&str> = targets
        .read
        .iter()
        .copied()
        .chain(targets.unread.iter().map(|unread| unread.section))
        .collect();
    only(sections, &known, at, problems);
    let read_rule = |name: &str, problems: &mut Problems| {
        let value = sections.get(name).filter(|_| targets.read.contains(&name))?;
        rule(value, &pointer(at, name), problems)
    };
    Naming {
        tables: read_rule(TABLES, problems),
        columns: read_rule(COLUMNS, problems),
    }
}

fn rule(value: &Value, at: &str, problems: &mut Problems) -> Option<Rule> {
    let Some(fields) = value.as_object() else {
        problems.push(at, format!("Expected an object with `{PREFIX}`, `{SUFFIX}` and `{CASE}`"));
        return None;
    };
    if fields.contains_key(NAME) {
        problems.push(&pointer(at, NAME), removed(NAME));
    }
    only(fields, &[PREFIX, SUFFIX, CASE, NAME], at, problems);
    let before = problems.0.len();
    let mut text = |key: &str| match fields.get(key) {
        None => String::new(),
        Some(Value::String(text)) if affix(text) => text.clone(),
        Some(_) => {
            problems.push(&pointer(at, key), affix_problem());
            String::new()
        }
    };
    let (prefix, suffix) = (text(PREFIX), text(SUFFIX));
    let case = match fields.get(CASE) {
        None => None,
        Some(value) => match value.as_str().and_then(Case::read) {
            Some(case) => Some(case),
            None => {
                problems.push(&pointer(at, CASE), format!("Expected `{SNAKE}`, `{CAMEL}` or `{PASCAL}`"));
                None
            }
        },
    };
    if fields.is_empty() {
        problems.push(at, format!("Expected `{PREFIX}`, `{SUFFIX}` and `{CASE}`"));
    }
    (problems.0.len() == before && !fields.contains_key(NAME)).then_some(Rule { prefix, suffix, case })
}

/// Whether `text` can be a rule's prefix or suffix: at most [`MAX_NAME_LENGTH`] characters.
fn affix(text: &str) -> bool {
    text.chars().count() <= MAX_NAME_LENGTH
}

/// What's wrong with a prefix or suffix that isn't one.
fn affix_problem() -> String {
    format!("Expected text of at most {MAX_NAME_LENGTH} characters")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_case_splits_words_as_orms_do() {
        assert_eq!(Case::Snake.apply("orderDate"), "order_date");
        assert_eq!(Case::Snake.apply("HTTPServerID"), "http_server_id");
        assert_eq!(Case::Snake.apply("line2Item"), "line2_item");
        assert_eq!(Case::Camel.apply("order_line"), "orderLine");
        assert_eq!(Case::Pascal.apply("order-line"), "OrderLine");
        assert_eq!(Case::Snake.apply("users"), "users");
        // Beyond ASCII too.
        assert_eq!(Case::Snake.apply("caféPrice"), "café_price");
        assert_eq!(Case::Pascal.apply("über_name"), "ÜberName");
        assert_eq!(Case::Camel.apply("Ärger_größe"), "ärgerGröße");
    }

    #[test]
    fn a_rule_names_what_the_orm_derives() {
        let mut problems = Problems::default();
        let naming = read(
            &json!({"tables": {"prefix": "shop_"}, "columns": {"case": "camel", "suffix": "_x"}}),
            "/naming",
            &ALL,
            &mut problems,
        );
        assert!(problems.is_empty(), "{problems}");
        assert_eq!(naming.tables.unwrap().apply("orders"), "shop_orders");
        assert_eq!(naming.columns.unwrap().apply("order_date"), "orderDate_x");
    }

    #[test]
    fn a_prefix_is_measured_in_characters_as_the_schema_counts_it() {
        let mut problems = Problems::default();
        let fits = "é".repeat(crate::constants::MAX_NAME_LENGTH);
        read(&json!({"tables": {"prefix": fits}}), "/naming", &ALL, &mut problems);
        assert!(problems.is_empty(), "{problems}");
        let over = "é".repeat(crate::constants::MAX_NAME_LENGTH + 1);
        read(&json!({"tables": {"suffix": over}}), "/naming", &ALL, &mut problems);
        assert_eq!(problems.0[0].pointer, "/naming/tables/suffix");
    }

    #[test]
    fn a_bad_rule_fails_naming_it() {
        let mut problems = Problems::default();
        let naming = read(
            &json!({"tables": {"prefix": "shop_", "name": "name"}, "columns": {"case": "kebab"}, "views": {}}),
            "/naming",
            &ALL,
            &mut problems,
        );
        assert!(naming.tables.is_none() && naming.columns.is_none());
        let found: Vec<(&str, &str)> = problems.0.iter().map(|p| (p.pointer.as_str(), p.message.as_str())).collect();
        assert!(
            found
                .iter()
                .any(|(at, message)| *at == "/naming/views" && message.contains("Unknown field `views`")),
            "{found:?}"
        );
        // A `name` hook is refused where it is written, pointing at a stage instead.
        assert!(
            found
                .iter()
                .any(|(at, message)| *at == "/naming/tables/name" && message.contains("stage")),
            "{found:?}"
        );
        assert!(found.iter().any(|(at, _)| *at == "/naming/columns/case"), "{found:?}");
        // A built-in that applies naming to tables only says why it doesn't read a column rule.
        let tables = Targets {
            read: &[TABLES],
            unread: &[crate::Unread {
                section: COLUMNS,
                reason: "only tables",
            }],
        };
        let mut problems = Problems::default();
        let naming = read(
            &json!({"tables": {"prefix": "a_"}, "columns": {"case": "snake"}}),
            "/naming",
            &tables,
            &mut problems,
        );
        assert_eq!(
            problems.0,
            [crate::Problem {
                pointer: "/naming/columns".into(),
                message: "only tables".into()
            }]
        );
        assert!(naming.tables.is_some() && naming.columns.is_none());
    }
}
