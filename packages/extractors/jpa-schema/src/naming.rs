//! Physical names: what the database calls the tables and columns JPA names.
//!
//! `jpa` keeps JPA's names as they are, as Hibernate's default physical naming
//! strategy does: the entity name for a table, the attribute name for a column.
//! `spring-boot` follows Spring Boot's defaults: Hibernate's
//! `CamelCaseToUnderscoresNamingStrategy` (`PhysicalNamingStrategySnakeCaseImpl`
//! in Hibernate 7) for every name, explicit ones included, and
//! `SpringImplicitNamingStrategy`'s join table names. Quoted names are kept as
//! written either way.

use anyhow::{Result, bail};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    Jpa,
    SpringBoot,
}

/// A name in quotes (`"\"Order\""` or `` "`Order`" ``), without them.
fn unquoted(name: &str) -> Option<&str> {
    let quoted = |open: char, close: char| name.strip_prefix(open).and_then(|rest| rest.strip_suffix(close));
    quoted('"', '"').or_else(|| quoted('`', '`'))
}

fn underscore_before(before: char, current: char, after: char) -> bool {
    (before.is_lowercase() || before.is_ascii_digit()) && current.is_uppercase() && (after.is_lowercase() || after.is_ascii_digit())
}

/// `orderLine` as `order_line`, as Hibernate's snake-case strategy converts it:
/// dots become underscores, an underscore goes before an uppercase letter between
/// lowercase letters or digits, and the result is lowercased.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.replace('.', "_").chars().collect();
    let mut result = String::new();
    for (index, c) in chars.iter().enumerate() {
        if index > 0 && index + 1 < chars.len() && underscore_before(chars[index - 1], *c, chars[index + 1]) {
            result.push('_');
        }
        result.push(*c);
    }
    result.to_lowercase()
}

impl Naming {
    pub fn from_input(value: Option<&Value>) -> Result<Self> {
        match value.map(|value| value.as_str()) {
            None | Some(Some("jpa")) => Ok(Naming::Jpa),
            Some(Some("spring-boot")) => Ok(Naming::SpringBoot),
            _ => bail!("inputs.naming must be \"jpa\" or \"spring-boot\""),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Naming::Jpa => "jpa",
            Naming::SpringBoot => "spring-boot",
        }
    }

    /// The physical name of a logical (explicit or default) one.
    pub fn physical(self, logical: &str) -> String {
        if let Some(name) = unquoted(logical) {
            return name.to_owned();
        }
        match self {
            Naming::Jpa => logical.to_owned(),
            Naming::SpringBoot => snake_case(logical),
        }
    }

    /// A join table's default name: JPA's `<owning table>_<other table>`, or
    /// Spring Boot's `<owning table>_<attribute>`.
    pub fn join_table(self, owner: &str, attribute: &str, target: &str) -> String {
        match self {
            Naming::Jpa => format!("{owner}_{target}"),
            Naming::SpringBoot => self.physical(&format!("{owner}_{attribute}")),
        }
    }
}
