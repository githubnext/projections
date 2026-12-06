//! The physical naming strategy a Spring Boot application's configuration sets:
//! `spring.jpa.hibernate.naming.physical-strategy` (in any of Spring's relaxed
//! spellings), or Hibernate's own `hibernate.physical_naming_strategy` under
//! `spring.jpa.properties`. Only active keys count: a commented-out example
//! doesn't.

/// What the configuration sets, ordered so that the one to follow is the greatest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Physical {
    Unset,
    /// Spring Boot's snake_case strategy, set explicitly.
    SnakeCase,
    /// Another strategy, such as Hibernate's standard one that keeps names as they are.
    Other,
}

/// The keys that set the strategy, normalized as [`normalized`] writes them.
const KEYS: [&str; 2] = [
    "spring.jpa.hibernate.naming.physicalstrategy",
    "spring.jpa.properties.hibernate.physicalnamingstrategy",
];

/// The strategies that convert names to snake_case as Spring Boot's default does.
const SNAKE_CASE: [&str; 3] = [
    "CamelCaseToUnderscoresNamingStrategy",
    "PhysicalNamingStrategySnakeCaseImpl",
    "SpringPhysicalNamingStrategy",
];

/// A key in lowercase without `-` and `_`, as Spring's relaxed binding reads it.
fn normalized(key: &str) -> String {
    key.chars().filter(|c| *c != '-' && *c != '_').collect::<String>().to_lowercase()
}

fn unquoted(value: &str) -> &str {
    value.trim().trim_matches(|c| c == '"' || c == '\'')
}

/// A `.properties` file's keys and values, without comments.
fn properties(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'))
        .filter_map(|line| {
            let split = line.find(['=', ':'])?;
            Some((line[..split].trim().to_owned(), unquoted(&line[split + 1..]).to_owned()))
        })
        .collect()
}

/// A YAML line without its comment.
fn uncommented(line: &str) -> &str {
    let comment = line
        .char_indices()
        .find(|(index, c)| *c == '#' && (*index == 0 || line[..*index].ends_with(char::is_whitespace)));
    comment.map_or(line, |(index, _)| &line[..index])
}

/// A YAML file's scalar values by their dotted key paths (`spring.jpa.open-in-view`), without comments.
fn yaml(text: &str) -> Vec<(String, String)> {
    let mut path: Vec<(usize, String)> = Vec::new();
    let mut values = Vec::new();
    for line in text.lines().map(uncommented) {
        let content = line.trim();
        if content == "---" {
            path.clear();
        }
        let Some((key, value)) = content.split_once(':').filter(|_| !content.starts_with('-')) else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        while path.last().is_some_and(|(depth, _)| *depth >= indent) {
            path.pop();
        }
        let key = unquoted(key).to_owned();
        if unquoted(value).is_empty() {
            path.push((indent, key));
        } else {
            let full = path
                .iter()
                .map(|(_, part)| part.as_str())
                .chain([key.as_str()])
                .collect::<Vec<_>>()
                .join(".");
            values.push((full, unquoted(value).to_owned()));
        }
    }
    values
}

/// What the configuration file `file` (its name says its format) with contents `text` sets.
pub(super) fn physical(file: &str, text: &str) -> Physical {
    let entries = if file.ends_with(".properties") {
        properties(text)
    } else {
        yaml(text)
    };
    entries
        .iter()
        .filter(|(key, _)| KEYS.contains(&normalized(key).as_str()))
        .map(|(_, value)| match value.rsplit('.').next() {
            Some(class) if SNAKE_CASE.contains(&class) => Physical::SnakeCase,
            _ => Physical::Other,
        })
        .max()
        .unwrap_or(Physical::Unset)
}
