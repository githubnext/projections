//! The shared database `naming` section: how an ORM names the tables and columns it derives from names in code, for
//! the database built-ins whose ORM has a naming layer (GORM's `NamingStrategy`, a JPA physical naming strategy,
//! Drizzle's `casing`). It applies only to the names the ORM derives, never to a name the schema states (`TableName()`,
//! `@Table(name)`, `@@map`), and after the ORM's own default:
//!
//! ```json
//! {"naming": {"tables": {"prefix": "shop_"}, "columns": {"case": "snake"}}}
//! ```
//!
//! A rule is tier 1, `prefix`, `suffix` and `case` (`snake`, `camel` or `pascal`, applied to the ORM's name before the
//! prefix and suffix), or tier 2, `name`: a CEL hook that sees `logical` (the name in code) and `name` (the ORM's
//! name) and returns the name, or null for the ORM's.

use crate::constants::{
    CAMEL, CASE, COLUMNS, LOGICAL_VARIABLE, MAX_NAME_LENGTH, NAME, NAME_VARIABLE, PASCAL, PREFIX, SNAKE, SUFFIX, TABLES,
};
use crate::{Environment, Hook, Meter, Problems, Scope, Ty, hook_source, only, pointer};
use serde_json::Value;
use std::sync::Arc;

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

/// How a table or column the ORM names is named.
pub enum Rule {
    /// Data: the ORM's name, in `case` if one is given, between `prefix` and `suffix`.
    Declared {
        prefix: String,
        suffix: String,
        case: Option<Case>,
    },
    /// A hook: the name a CEL hook returns, or the ORM's for null.
    Hook(Hook),
}

impl Rule {
    /// Checks a rule made by hand as [`read`] checks a definition's: a declared rule's prefix and suffix each text of at
    /// most [`MAX_NAME_LENGTH`] characters (a hook is checked when it's compiled). Each problem is at `at`, the rule's
    /// pointer.
    pub fn check(&self, at: &str) -> Result<(), Problems> {
        let mut problems = Problems::default();
        if let Rule::Declared { prefix, suffix, .. } = self {
            for (key, text) in [(PREFIX, prefix), (SUFFIX, suffix)] {
                if !affix(text) {
                    problems.push(&pointer(at, key), affix_problem());
                }
            }
        }
        problems.or(())
    }

    /// The name of what is `logical` in code and `name` by the ORM's default, charged to `meter`.
    pub fn apply(&self, logical: &str, name: &str, meter: &Arc<Meter>) -> Result<String, Problems> {
        match self {
            Rule::Declared { prefix, suffix, case } => {
                let named = case.map_or_else(|| name.to_owned(), |case| case.apply(name));
                Ok(format!("{prefix}{named}{suffix}"))
            }
            Rule::Hook(hook) => {
                let (logical, name) = (Value::String(logical.to_owned()), Value::String(name.to_owned()));
                match hook.evaluate(&[(LOGICAL_VARIABLE, &logical), (NAME_VARIABLE, &name)], meter) {
                    Ok(Value::String(named)) if !named.is_empty() => Ok(named),
                    Ok(Value::Null) => Ok(name.as_str().unwrap_or_default().to_owned()),
                    Ok(other) => {
                        let mut problems = Problems::default();
                        problems.push(hook.path(), format!("A naming hook returns a nonempty string or null, not {other}"));
                        Err(problems)
                    }
                    Err(failure) => {
                        let mut problems = Problems::default();
                        problems.diagnostics(failure);
                        Err(problems)
                    }
                }
            }
        }
    }
}

/// A built-in's `naming`: a rule for the tables and one for the columns its ORM names, each optional.
#[derive(Default)]
pub struct Naming {
    pub tables: Option<Rule>,
    pub columns: Option<Rule>,
}

/// What a naming hook sees.
pub fn scope() -> Scope {
    Scope::default().with(LOGICAL_VARIABLE, Ty::String).with(NAME_VARIABLE, Ty::String)
}

impl Rule {
    /// A tier 2 rule: the hook `source`, checked.
    pub fn hook(source: &str, environment: &Environment) -> Result<Self, Problems> {
        environment
            .compile(source, NAME, &[(NAME, scope())], &Ty::String)
            .map(Rule::Hook)
            .map_err(|failure| {
                let mut problems = Problems::default();
                problems.diagnostics(failure);
                problems
            })
    }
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
pub fn read(value: &Value, at: &str, targets: &Targets, environment: &Environment, problems: &mut Problems) -> Naming {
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
        rule(value, &pointer(at, name), environment, problems)
    };
    Naming {
        tables: read_rule(TABLES, problems),
        columns: read_rule(COLUMNS, problems),
    }
}

fn rule(value: &Value, at: &str, environment: &Environment, problems: &mut Problems) -> Option<Rule> {
    let Some(fields) = value.as_object() else {
        problems.push(
            at,
            format!("Expected an object with `{PREFIX}`, `{SUFFIX}` and `{CASE}`, or `{NAME}`"),
        );
        return None;
    };
    only(fields, &[PREFIX, SUFFIX, CASE, NAME], at, problems);
    if let Some(source) = fields.get(NAME) {
        if [PREFIX, SUFFIX, CASE].iter().any(|key| fields.contains_key(*key)) {
            problems.push(
                at,
                format!("A naming rule is `{NAME}` alone, or `{PREFIX}`, `{SUFFIX}` and `{CASE}`"),
            );
            return None;
        }
        let at = pointer(at, NAME);
        let source = hook_source(source, &at, problems)?;
        return match environment.compile(source, &at, &[(NAME, scope())], &Ty::String) {
            Ok(hook) => Some(Rule::Hook(hook)),
            Err(failure) => {
                problems.diagnostics(failure);
                None
            }
        };
    }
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
        problems.push(at, format!("Expected `{PREFIX}`, `{SUFFIX}` and `{CASE}`, or `{NAME}`"));
    }
    (problems.0.len() == before).then_some(Rule::Declared { prefix, suffix, case })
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
    use crate::DEFAULT_BUDGET;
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
        let environment = Environment::new();
        let meter = Meter::new(DEFAULT_BUDGET);
        let mut problems = Problems::default();
        let naming = read(
            &json!({"tables": {"prefix": "shop_"}, "columns": {"case": "camel", "suffix": "_x"}}),
            "/naming",
            &ALL,
            &environment,
            &mut problems,
        );
        assert!(problems.is_empty(), "{problems}");
        assert_eq!(naming.tables.unwrap().apply("Order", "orders", &meter).unwrap(), "shop_orders");
        assert_eq!(
            naming.columns.unwrap().apply("OrderDate", "order_date", &meter).unwrap(),
            "orderDate_x"
        );
        let hook = Rule::hook("logical.endsWith('Audit') ? 'audit_' + name : null", &environment).unwrap();
        assert_eq!(hook.apply("OrderAudit", "order_audits", &meter).unwrap(), "audit_order_audits");
        assert_eq!(hook.apply("Order", "orders", &meter).unwrap(), "orders");
        // A hook that returns an empty name fails where it is written.
        let mut problems = Problems::default();
        let naming = read(&json!({"tables": {"name": "''"}}), "/naming", &ALL, &environment, &mut problems);
        let failure = naming.tables.unwrap().apply("Order", "orders", &meter).unwrap_err();
        assert_eq!(failure.0[0].pointer, "/naming/tables/name");
    }

    #[test]
    fn a_prefix_is_measured_in_characters_as_the_schema_counts_it() {
        let environment = Environment::new();
        let mut problems = Problems::default();
        let fits = "é".repeat(crate::constants::MAX_NAME_LENGTH);
        read(&json!({"tables": {"prefix": fits}}), "/naming", &ALL, &environment, &mut problems);
        assert!(problems.is_empty(), "{problems}");
        let over = "é".repeat(crate::constants::MAX_NAME_LENGTH + 1);
        read(&json!({"tables": {"suffix": over}}), "/naming", &ALL, &environment, &mut problems);
        assert_eq!(problems.0[0].pointer, "/naming/tables/suffix");
    }

    #[test]
    fn a_bad_rule_fails_naming_it() {
        let environment = Environment::new();
        let mut problems = Problems::default();
        read(
            &json!({"tables": {"prefix": "shop_", "name": "name"}, "columns": {"case": "kebab"}, "views": {}}),
            "/naming",
            &ALL,
            &environment,
            &mut problems,
        );
        let found: Vec<(&str, &str)> = problems.0.iter().map(|p| (p.pointer.as_str(), p.message.as_str())).collect();
        assert!(
            found
                .iter()
                .any(|(at, message)| *at == "/naming/views" && message.contains("Unknown field `views`")),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|(at, message)| *at == "/naming/tables" && message.contains("`name` alone")),
            "{found:?}"
        );
        assert!(found.iter().any(|(at, _)| *at == "/naming/columns/case"), "{found:?}");
        let mut problems = Problems::default();
        read(
            &json!({"tables": {"name": "size(logical)"}}),
            "/naming",
            &ALL,
            &environment,
            &mut problems,
        );
        assert_eq!(problems.0[0].pointer, "/naming/tables/name");
        assert!(problems.0[0].message.contains("returns int, not string"), "{problems}");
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
            &environment,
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
        let mut problems = Problems::default();
        read(
            &json!({"tables": {"name": "size(logical)"}}),
            "/naming",
            &tables,
            &environment,
            &mut problems,
        );
        assert_eq!(problems.0[0].pointer, "/naming/tables/name");
        assert!(problems.0[0].message.contains("returns int, not string"), "{problems}");
    }
}
