//! The `nuget-dependencies` proposal restores every project, and says which of them can be restored only with
//! properties their build passes, which nothing in the repository sets: a package version that is an environment
//! variable (`Version="$(RELEASE_VERSION)"`), or the .NET SDK imported only when a property is set. Each is skipped
//! with a limitation; the need says so, naming the property, never guessing its value.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

const EXTRACTOR: &str = "nuget-dependencies";

/// The project files the extractor restores.
const PROJECTS: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];

/// The files that can set an MSBuild property for a restore: project files, the props and targets they import, and
/// response files (`Directory.Build.rsp`).
const SETTERS: [&str; 6] = [".csproj", ".fsproj", ".vbproj", ".props", ".targets", ".rsp"];

/// The most of one file read.
const MAX_FILE: u64 = 1024 * 1024;

/// The most projects a need names.
const NAMED: usize = 3;

/// A package version that is one property, named like an environment variable, which the SDK never defines.
static VERSION: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r#"<PackageReference\b[^>]*?\bVersion\s*=\s*["']\$\(([A-Z][A-Z0-9_]*)\)["']"#).expect("valid pattern")
});

/// An `Import` element.
static IMPORT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"<Import\b[^>]*>").expect("valid pattern"));

/// A `Condition` attribute's value.
static CONDITION: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r#"\bCondition\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("valid pattern"));

/// A property reference, `$(Name)`.
static PROPERTY: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\$\(([A-Za-z_][\w.-]*)\)").expect("valid pattern"));

/// An element that can set a property, `<Name>` or `<Name Condition="…">`, or a response file's `-p:Name=`.
static SET: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"<([A-Za-z_][\w.-]*)[\s/>]|(?i:[-/](?:p|property):)([A-Za-z_][\w.-]*)\s*=").expect("valid pattern")
});

/// The configuration need of the `extractor` proposal `definition`, for the project at `root` with `files`: the
/// projects it restores that can be restored only with properties their build passes.
pub(super) fn prepare(definition: &Value, extractor: &str, root: &Path, files: &[String]) -> Vec<Value> {
    if extractor != EXTRACTOR || definition["inputs"].get("projects").is_some() || definition["inputs"].get("assetsPaths").is_some() {
        return Vec::new();
    }
    let root = crate::project::directory(root);
    let texts: Vec<(&String, String)> = files
        .iter()
        .filter(|file| SETTERS.iter().any(|extension| file.ends_with(extension)))
        .filter_map(|file| Some((file, read(&root.join(file.as_str()))?)))
        .collect();
    let set: BTreeSet<&str> = texts
        .iter()
        .flat_map(|(_, text)| SET.captures_iter(text))
        .filter_map(|captures| captures.get(1).or_else(|| captures.get(2)))
        .map(|name| name.as_str())
        .collect();
    let unset: Vec<String> = texts
        .iter()
        .filter(|(file, _)| PROJECTS.iter().any(|extension| file.ends_with(extension)))
        .filter_map(|(file, text)| {
            let properties = passed(text, &set);
            (!properties.is_empty()).then(|| format!("{file} ({})", properties.join(", ")))
        })
        .collect();
    if unset.is_empty() {
        return Vec::new();
    }
    let mut named = unset[..unset.len().min(NAMED)].join(", ");
    if unset.len() > NAMED {
        named.push_str(&format!(" and {} more", unset.len() - NAMED));
    }
    vec![json!({"kind": "configuration", "message": format!(
        "{named} can be restored only with properties their build passes, which nothing in the repository sets, so each is skipped with a limitation: list the environment variables that set them in execution.environment, or set inputs.projects to the projects to restore"
    )})]
}

/// The properties, as `$(Name)`, that the project file `text` can be restored only with and that nothing in `set`
/// sets: a package version that is one, or a condition on each of its .NET SDK imports when it imports the SDK no
/// other way.
fn passed(text: &str, set: &BTreeSet<&str>) -> Vec<String> {
    let unset = |name: &str| !set.contains(name) && !name.starts_with("MSBuild");
    let mut properties: BTreeSet<&str> = VERSION
        .captures_iter(text)
        .map(|captures| captures.get(1).map_or("", |name| name.as_str()))
        .filter(|name| unset(name))
        .collect();
    let imports: Vec<&str> = IMPORT
        .find_iter(text)
        .map(|import| import.as_str())
        .filter(|import| import.contains("Sdk="))
        .collect();
    let sdk = text.contains("<Project Sdk=") || text.contains("<Sdk ");
    if !sdk && !imports.is_empty() {
        let conditions: Vec<Vec<&str>> = imports
            .iter()
            .map(|import| {
                CONDITION
                    .captures(import)
                    .and_then(|captures| captures.get(1).or_else(|| captures.get(2)))
                    .map(|condition| {
                        PROPERTY
                            .captures_iter(condition.as_str())
                            .filter_map(|captures| captures.get(1).map(|name| name.as_str()))
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        // Each import depends on a property nothing sets.
        if conditions
            .iter()
            .all(|names| !names.is_empty() && names.iter().all(|name| unset(name)))
        {
            properties.extend(conditions.into_iter().flatten());
        }
    }
    properties.into_iter().map(|name| format!("$({name})")).collect()
}

fn read(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::prepare;
    use serde_json::json;

    fn needs(entries: &[(&str, &str)]) -> Vec<serde_json::Value> {
        let root = tempfile::tempdir().unwrap();
        for (file, text) in entries {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        // In byte order, as a revision lists them.
        let mut files: Vec<String> = entries.iter().map(|(file, _)| (*file).to_owned()).collect();
        files.sort();
        prepare(
            &json!({"extractor": "nuget-dependencies"}),
            "nuget-dependencies",
            root.path(),
            &files,
        )
    }

    #[test]
    fn projects_that_restore_only_with_properties_their_build_passes_are_named() {
        let app = ("src/App/App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        let versioned = (
            "test/Hosting/Hosting.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=\"Example.Sdk\" Version=\"$(RELEASE_VERSION)\" /></ItemGroup></Project>",
        );
        let conditional = (
            "src/Shim/Shim.csproj",
            "<Project>\n  <Import Project=\"Sdk.props\" Sdk=\"Microsoft.NET.Sdk\" Condition=\"'$(SDKToUse)' == 'Microsoft.NET.Sdk'\" />\n  <Import Project=\"Sdk.targets\" Sdk=\"Microsoft.NET.Sdk\" Condition=\"'$(SDKToUse)' == 'Microsoft.NET.Sdk'\" />\n</Project>",
        );
        assert_eq!(needs(&[app]), Vec::<serde_json::Value>::new());
        let found = needs(&[app, versioned, conditional]);
        assert_eq!(
            found,
            [json!({"kind": "configuration", "message": concat!(
                "src/Shim/Shim.csproj ($(SDKToUse)), test/Hosting/Hosting.csproj ($(RELEASE_VERSION)) can be restored only with",
                " properties their build passes, which nothing in the repository sets, so each is skipped with a limitation: list",
                " the environment variables that set them in execution.environment, or set inputs.projects to the projects to restore",
            )})]
        );
        // A property the repository sets, in props a project imports or a response file, restores; so does a
        // PascalCase property, which the SDK may define, and an SDK imported another way.
        let props = (
            "Directory.Build.props",
            "<Project><PropertyGroup><RELEASE_VERSION>1.0.0</RELEASE_VERSION></PropertyGroup></Project>",
        );
        let rsp = ("Directory.Build.rsp", "-p:SDKToUse=Microsoft.NET.Sdk\n");
        assert!(needs(&[app, versioned, conditional, props, rsp]).is_empty());
        let bundled = (
            "src/Tool/Tool.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=\"Example\" Version=\"$(BundledNETCoreAppPackageVersion)\" /></ItemGroup></Project>",
        );
        let unconditional = (
            "src/Plain/Plain.csproj",
            "<Project><Import Project=\"Sdk.props\" Sdk=\"Microsoft.NET.Sdk\" /><Import Project=\"Sdk.targets\" Sdk=\"Microsoft.NET.Sdk\" /></Project>",
        );
        assert!(needs(&[bundled, unconditional]).is_empty());
        // A definition that names its projects or reads assets restores nothing else.
        let root = tempfile::tempdir().unwrap();
        let named = json!({"extractor": "nuget-dependencies", "inputs": {"projects": ["src/App/App.csproj"]}});
        assert!(prepare(&named, "nuget-dependencies", root.path(), &[]).is_empty());
    }
}
