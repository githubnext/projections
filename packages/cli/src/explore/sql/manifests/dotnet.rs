//! .NET project files (`.csproj`, `.fsproj`, `.vbproj`), by the packages their `PackageReference` items reference once
//! their `Remove`s apply. MSBuild isn't evaluated: an item or `ItemGroup` whose `Condition` is literally false is left
//! out, and any other condition counts as met.

use super::xml::{Event, Kind, Tag, events};

/// NuGet packages that are database drivers or EF Core providers, and their families. An ID names a package itself,
/// or one under it (`Npgsql.EntityFrameworkCore.PostgreSQL` under `Npgsql`), in any case.
const NUGET: &[(&str, &str)] = &[
    ("Npgsql", "postgresql"),
    ("Pomelo.EntityFrameworkCore.MySql", "mysql"),
    ("MySqlConnector", "mysql"),
    ("MySql.Data", "mysql"),
    ("MySql.EntityFrameworkCore", "mysql"),
    ("Microsoft.EntityFrameworkCore.SqlServer", "sqlserver"),
    ("Microsoft.Data.SqlClient", "sqlserver"),
    ("System.Data.SqlClient", "sqlserver"),
    ("Microsoft.EntityFrameworkCore.Sqlite", "sqlite"),
    ("Microsoft.Data.Sqlite", "sqlite"),
    ("Oracle.ManagedDataAccess", "oracle"),
    ("Oracle.EntityFrameworkCore", "oracle"),
];

/// The element whose items are package references.
const REFERENCE: &str = "PackageReference";

/// The element that groups items, and whose condition applies to each.
const ITEM_GROUP: &str = "ItemGroup";

/// A project's package references, outside comments: each `Include`'s packages, less those a later `Remove` removes,
/// and none in an item or `ItemGroup` that is disabled with a literally false `Condition`.
pub(super) fn dotnet(text: &str) -> Vec<&'static str> {
    let mut packages: Vec<String> = Vec::new();
    // Whether each enclosing `ItemGroup` is disabled.
    let mut groups: Vec<bool> = Vec::new();
    for event in events(text) {
        let Event::Tag(tag) = event else { continue };
        match (tag.name, tag.kind) {
            (ITEM_GROUP, Kind::Open) => groups.push(disabled(&tag)),
            (ITEM_GROUP, Kind::Close) => {
                groups.pop();
            }
            (REFERENCE, Kind::Open | Kind::Empty) if !disabled(&tag) && !groups.contains(&true) => {
                if let Some(include) = tag.attribute("Include") {
                    packages.extend(items(&include).map(str::to_owned));
                }
                if let Some(remove) = tag.attribute("Remove") {
                    for removed in items(&remove) {
                        packages.retain(|package| !package.eq_ignore_ascii_case(removed));
                    }
                }
            }
            _ => {}
        }
    }
    packages.iter().filter_map(|package| family(package)).collect()
}

/// The items of an `Include` or `Remove` list: its `;`-separated parts, trimmed.
fn items(list: &str) -> impl Iterator<Item = &str> {
    list.split(';').map(str::trim).filter(|item| !item.is_empty())
}

/// Whether `tag` is disabled: its `Condition` is literally false (`false`, or `'false'`), in any case and spacing.
fn disabled(tag: &Tag) -> bool {
    tag.attribute("Condition").is_some_and(|condition| {
        let condition = condition.trim();
        let unquoted = condition
            .strip_prefix('\'')
            .and_then(|inner| inner.strip_suffix('\''))
            .unwrap_or(condition);
        unquoted.trim().eq_ignore_ascii_case("false")
    })
}

/// The family of the NuGet package `id`.
fn family(id: &str) -> Option<&'static str> {
    NUGET.iter().find(|(known, _)| names(known, id)).map(|(_, family)| *family)
}

/// Whether `id` is the package `known` or one under it, in any case.
fn names(known: &str, id: &str) -> bool {
    let Some(start) = id.get(..known.len()) else { return false };
    start.eq_ignore_ascii_case(known) && matches!(id.as_bytes().get(known.len()), None | Some(b'.'))
}

#[cfg(test)]
mod tests;
