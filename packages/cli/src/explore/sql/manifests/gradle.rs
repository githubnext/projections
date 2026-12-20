//! Gradle builds, by the dependency coordinates they declare outside comments, `exclude` clauses and the build's own
//! tooling.

use super::jvm_go::coordinate;
use lexer::{Language, without_comments};
use tooling::without_tooling;

mod lexer;
mod tooling;

/// A Groovy Gradle build's (`build.gradle`) dependency coordinates, as [`coordinates`] reads them.
pub(super) fn groovy(text: &str) -> Vec<&'static str> {
    coordinates(text, Language::Groovy)
}

/// A Kotlin Gradle build's (`build.gradle.kts`) dependency coordinates, as [`coordinates`] reads them.
pub(super) fn kotlin(text: &str) -> Vec<&'static str> {
    coordinates(text, Language::Kotlin)
}

/// A Gradle build's dependency coordinates, outside comments, `exclude` clauses and the build's own tooling (its
/// `buildscript` block and `classpath` declarations): each quoted `group:artifact[:version]`, and
/// `group: '...', name: '...'` maps.
fn coordinates(text: &str, language: Language) -> Vec<&'static str> {
    let text = without_tooling(&without_comments(text, language), language);
    let quoted = |line: &str| -> Vec<String> { line.split(['"', '\'']).skip(1).step_by(2).map(str::to_owned).collect() };
    let mut found = Vec::new();
    // A declaration's inline exclusions follow it: only what comes before `exclude` on a line is declared.
    for line in text.lines().map(|line| line.split("exclude").next().unwrap_or(line)) {
        let strings = quoted(line);
        if let (Some(group), Some(name)) = (named(line, "group"), named(line, "name")) {
            found.extend(coordinate(&group, &name));
            continue;
        }
        for string in strings {
            let mut parts = string.split(':');
            if let (Some(group), Some(artifact)) = (parts.next(), parts.next()) {
                found.extend(coordinate(group, artifact));
            }
        }
    }
    found
}

/// The quoted value of `key:` (or `key =`) on a Gradle `line`: `group: 'org.postgresql'`.
fn named(line: &str, key: &str) -> Option<String> {
    let at = line.find(&format!("{key}:")).or_else(|| line.find(&format!("{key} =")))?;
    let rest = &line[at + key.len() + 1..];
    let start = rest.find(['"', '\''])?;
    let quote = rest[start..].chars().next()?;
    let value = rest[start + 1..].split(quote).next()?;
    Some(value.to_owned())
}

#[cfg(test)]
mod tests;
