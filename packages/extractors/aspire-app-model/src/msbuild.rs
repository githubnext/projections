//! What an AppHost's project files say: the projects they reference, and whether a project is a test project, whose
//! throwaway `DistributedApplication`s (a fixture's) aren't the application's AppHost.

use projections_extractor_sdk::{Context, parent};
use std::collections::BTreeMap;

/// Directory names that hold tests, and the last `.`-separated word of a test project's directory
/// (`Shop.AppHost.UnitTests`).
const TEST_DIRECTORIES: [&str; 6] = ["test", "tests", "unittests", "integrationtests", "functionaltests", "e2etests"];

/// Packages and SDKs only a test project references: a test SDK, a test framework, or Aspire's testing builder.
const TEST_PACKAGES: [&str; 10] = [
    "Microsoft.NET.Test.Sdk",
    "MSTest.Sdk",
    "MSTest",
    "MSTest.TestFramework",
    "xunit",
    "xunit.v3",
    "xunit.core",
    "NUnit",
    "TUnit",
    "Aspire.Hosting.Testing",
];

/// Whether `file` is under a directory of tests (`tests/`, `Shop.AppHost.Tests/`).
pub(crate) fn in_test_directory(file: &str) -> bool {
    let mut segments: Vec<&str> = file.split('/').collect();
    segments.pop();
    segments.iter().any(|segment| {
        let segment = segment.to_ascii_lowercase();
        let last = segment.rsplit('.').next().unwrap_or_default();
        TEST_DIRECTORIES.contains(&segment.as_str()) || (segment.contains('.') && TEST_DIRECTORIES.contains(&last))
    })
}

/// The directory of the nearest project file at or above `file`'s, among `projects` by directory; `.` when none is.
pub(crate) fn project_directory<'a>(projects: &'a BTreeMap<String, Vec<String>>, file: &str) -> &'a str {
    let mut directory = parent(file);
    loop {
        if let Some((found, _)) = projects.get_key_value(directory) {
            return found;
        }
        if directory == "." || directory.is_empty() {
            return ".";
        }
        directory = parent(directory);
    }
}

/// Whether the project `file` belongs to (the nearest project file at or above its directory, among `projects` by
/// directory) is a test project: it sets `IsTestProject`, or references a test SDK or framework. `known` remembers
/// each project file's answer.
pub(crate) fn in_test_project(
    cx: &Context,
    projects: &BTreeMap<String, Vec<String>>,
    file: &str,
    known: &mut BTreeMap<String, bool>,
) -> bool {
    let Some(found) = projects.get(project_directory(projects, file)) else {
        return false;
    };
    found.iter().any(|project| {
        *known
            .entry(project.clone())
            .or_insert_with(|| cx.read_source(project).is_ok_and(|text| test_project(&text)))
    })
}

/// Whether a project file's text is a test project's.
pub(crate) fn test_project(text: &str) -> bool {
    let text = &without_comments(text);
    let set = text.split("<IsTestProject>").skip(1).any(|rest| {
        rest.split('<')
            .next()
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
    });
    let named = |name: &str| TEST_PACKAGES.iter().any(|package| name.trim().eq_ignore_ascii_case(package));
    // `<Project Sdk="MSTest.Sdk/3.6.0">`, or `<Sdk Name="MSTest.Sdk" />`.
    let sdk = elements(text, "Project")
        .into_iter()
        .filter_map(|attributes| attribute(attributes, "Sdk"))
        .chain(
            elements(text, "Sdk")
                .into_iter()
                .filter_map(|attributes| attribute(attributes, "Name")),
        )
        .any(|sdk| sdk.split(';').any(|sdk| named(sdk.split('/').next().unwrap_or_default())));
    let package = elements(text, "PackageReference")
        .into_iter()
        .filter_map(|attributes| attribute(attributes, "Include"))
        .any(|name| named(&name));
    set || sdk || package
}

/// The attributes of each `<name …>` element of an MSBuild file, as written.
pub(crate) fn elements<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    text.match_indices(&open)
        .filter_map(|(at, _)| {
            let rest = &text[at + open.len()..];
            // `<ProjectReference` isn't `<Project`.
            if !rest.starts_with(|character: char| character.is_whitespace() || character == '>' || character == '/') {
                return None;
            }
            rest.find('>').map(|end| &rest[..end])
        })
        .collect()
}

/// The value of attribute `name` among an element's `attributes`.
pub(crate) fn attribute(attributes: &str, name: &str) -> Option<String> {
    let mut rest = attributes;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].trim_start();
        if before.is_none_or(char::is_whitespace)
            && let Some(value) = after.strip_prefix('=')
        {
            let value = value.trim_start();
            let quote = value.chars().next().filter(|quote| *quote == '"' || *quote == '\'')?;
            let value = &value[1..];
            return value.find(quote).map(|end| value[..end].to_owned());
        }
        rest = &rest[at + name.len()..];
    }
    None
}

/// An MSBuild file's text without its `<!-- … -->` comments, which declare nothing.
pub(crate) fn without_comments(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        kept.push_str(&rest[..start]);
        rest = rest[start + 4..].find("-->").map_or("", |end| &rest[start + 4 + end + 3..]);
    }
    kept.push_str(rest);
    kept
}
