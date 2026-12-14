//! The `nuget-dependencies` proposal restores every project, and says which of them can be restored only with
//! properties their build passes, which nothing in the repository sets: a package version that is an environment
//! variable (`Version="$(RELEASE_VERSION)"`), or the .NET SDK imported only when a property is set. Each is skipped
//! with a limitation; the need says so, naming the property, never guessing its value.

use super::policies::{Policy, configuration};
use super::steps::Toolchain;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

const EXTRACTOR: &str = "nuget-dependencies";

/// Proposed with the configuration a restore needs.
pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR)
    .prepare(|definition, scan, _, _| configuration(prepare(definition, scan.id, scan.root, scan.listing.every)))
    .toolchain(Toolchain::DotNet)];

/// The project files the extractor restores.
const PROJECTS: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];

/// The files that can set an MSBuild property for a restore: project files, the props and targets they import, and
/// response files (`Directory.Build.rsp`).
const SETTERS: [&str; 6] = [".csproj", ".fsproj", ".vbproj", ".props", ".targets", ".rsp"];

/// The most of one file read.
const MAX_FILE: u64 = 1024 * 1024;

/// The most projects a need names.
const NAMED: usize = 3;

/// A package reference: its whole opening tag.
static REFERENCE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"<PackageReference\b[^>]*>").expect("valid pattern"));

/// A version that is one property, named like an environment variable, which the SDK never defines.
static VERSION: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r#"\bVersion\s*=\s*["']\$\(([A-Z][A-Z0-9_]*)\)["']"#).expect("valid pattern"));

/// An `Import` element.
static IMPORT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"<Import\b[^>]*>").expect("valid pattern"));

/// An `Sdk` attribute.
static SDK_ATTRIBUTE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\bSdk\s*=").expect("valid pattern"));

/// A project that imports an SDK unconditionally: `<Project … Sdk="…">` or an `<Sdk>` element.
static SDK_PROJECT: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"<Project\b[^>]*\bSdk\s*=|<Sdk\b").expect("valid pattern"));

/// A `Condition` attribute's value.
static CONDITION: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r#"\bCondition\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("valid pattern"));

/// A condition that is one comparison of one property with a literal, either way round: `'$(Name)' != ''`.
static COMPARISON: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^\s*(?:'\$\(([A-Za-z_][\w.-]*)\)'\s*(==|!=)\s*'([^'$]*)'|'([^'$]*)'\s*(==|!=)\s*'\$\(([A-Za-z_][\w.-]*)\)')\s*$")
        .expect("valid pattern")
});

/// An XML comment.
static COMMENT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?s)<!--.*?-->").expect("valid pattern"));

/// An element that can set a property, `<Name>` or `<Name Condition="…">`, or a response file's `-p:Name=`.
static SET: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"<([A-Za-z_][\w.-]*)[\s/>]|(?i:[-/](?:p|property):)([A-Za-z_][\w.-]*)\s*=").expect("valid pattern")
});

/// The configuration need of the `extractor` proposal `definition`, for the project at `root` with `files` (every one,
/// those in directories that propose nothing too, as the extractor restores them all): the
/// projects it restores that can be restored only with properties their build passes.
pub(super) fn prepare(definition: &Value, extractor: &str, root: &Path, files: &[String]) -> Vec<Value> {
    if extractor != EXTRACTOR || definition["inputs"].get("projects").is_some() || definition["inputs"].get("assetsPaths").is_some() {
        return Vec::new();
    }
    let root = crate::project::directory(root);
    let texts: Vec<(&String, String)> = files
        .iter()
        .filter(|file| SETTERS.iter().any(|extension| file.ends_with(extension)))
        .filter_map(|file| Some((file, COMMENT.replace_all(&read(&root.join(file.as_str()))?, "").into_owned())))
        .collect();
    // MSBuild property names are case-insensitive.
    let set: BTreeSet<String> = texts
        .iter()
        .flat_map(|(_, text)| SET.captures_iter(text))
        .filter_map(|captures| captures.get(1).or_else(|| captures.get(2)))
        .map(|name| name.as_str().to_ascii_lowercase())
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

/// The properties, as `$(Name)`, that the project file `text`, without comments, can be restored only with and that
/// nothing in `set` (lowercase) sets: the version of a package reference that is active without it (neither it nor its
/// item group is conditional), or the one each of its .NET SDK imports is demonstrably skipped without, when it
/// imports the SDK no other way.
fn passed(text: &str, set: &BTreeSet<String>) -> Vec<String> {
    let unset = |name: &str| !set.contains(&name.to_ascii_lowercase()) && !name.starts_with("MSBuild");
    let mut properties: BTreeSet<&str> = REFERENCE
        .find_iter(text)
        .filter(|reference| !reference.as_str().contains("Condition") && unconditional(text, reference.start()))
        .filter_map(|reference| VERSION.captures(reference.as_str())?.get(1).map(|name| name.as_str()))
        .filter(|name| unset(name))
        .collect();
    let imports: Vec<&str> = IMPORT
        .find_iter(text)
        .map(|import| import.as_str())
        .filter(|import| SDK_ATTRIBUTE.is_match(import))
        .collect();
    if !SDK_PROJECT.is_match(text) && !imports.is_empty() {
        let skipped: Option<Vec<&str>> = imports.iter().map(|import| skipped_without(import, &unset)).collect();
        if let Some(names) = skipped {
            properties.extend(names);
        }
    }
    properties.into_iter().map(|name| format!("$({name})")).collect()
}

/// Whether the element at `at` in project `text` is in no conditional item group or `When`.
fn unconditional(text: &str, at: usize) -> bool {
    let before = &text[..at];
    let group = before.rfind("<ItemGroup").filter(|&open| !before[open..].contains("</ItemGroup"));
    let conditional = group.is_some_and(|open| before[open..].split('>').next().is_some_and(|tag| tag.contains("Condition")));
    let when = before.rfind("<When").is_some_and(|open| !before[open..].contains("</When"));
    !conditional && !when
}

/// The property without which the SDK `import` is demonstrably skipped, when nothing sets it: its condition is one
/// comparison of the property with a literal that is false when the property is empty (`'$(Name)' != ''`,
/// `'$(Name)' == 'value'`). `None` for any other import.
fn skipped_without<'a>(import: &'a str, unset: &impl Fn(&str) -> bool) -> Option<&'a str> {
    let condition = CONDITION.captures(import)?;
    let condition = condition.get(1).or_else(|| condition.get(2))?.as_str();
    let comparison = COMPARISON.captures(condition)?;
    let name = comparison.get(1).or_else(|| comparison.get(6))?.as_str();
    let operator = comparison.get(2).or_else(|| comparison.get(5))?.as_str();
    let literal = comparison.get(3).or_else(|| comparison.get(4))?.as_str();
    // MSBuild compares strings case-insensitively; the property is empty when nothing sets it.
    let holds = (literal.is_empty()) == (operator == "==");
    (!holds && unset(name)).then_some(name)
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

    #[test]
    fn only_properties_a_restore_demonstrably_needs_are_named() {
        let named = |entries: &[(&str, &str)]| needs(entries).len() == 1;
        let project = |body: &str| format!("<Project Sdk=\"Microsoft.NET.Sdk\">{body}</Project>");
        let reference = "<PackageReference Include=\"Example\" Version=\"$(RELEASE_VERSION)\" />";
        let plain = project(&format!("<ItemGroup>{reference}</ItemGroup>"));
        assert!(named(&[("A/A.csproj", &plain)]));
        // Commented out, it is no reference; nor does a commented-out setting set it.
        let commented = project(&format!("<!-- <ItemGroup>{reference}</ItemGroup> -->"));
        assert!(!named(&[("A/A.csproj", &commented)]));
        let props = "<Project><!-- <RELEASE_VERSION>1</RELEASE_VERSION> --></Project>";
        assert!(named(&[("A/A.csproj", &plain), ("Directory.Build.props", props)]));
        // Property names are case-insensitive.
        let lowercase = "<Project><PropertyGroup><release_version>1</release_version></PropertyGroup></Project>";
        assert!(!named(&[("A/A.csproj", &plain), ("Directory.Build.props", lowercase)]));
        // A reference that is conditional itself, or in a conditional item group or When, may be left out without it.
        let own = project(
            "<ItemGroup><PackageReference Include=\"Example\" Version=\"$(RELEASE_VERSION)\" Condition=\"'$(RELEASE_VERSION)' != ''\" /></ItemGroup>",
        );
        let group = project(&format!(
            "<ItemGroup Condition=\"'$(RELEASE_VERSION)' != ''\">{reference}</ItemGroup>"
        ));
        let when = project(&format!(
            "<Choose><When Condition=\"'$(RELEASE_VERSION)' != ''\"><ItemGroup>{reference}</ItemGroup></When></Choose>"
        ));
        for text in [own, group, when] {
            assert!(!named(&[("A/A.csproj", &text)]), "{text}");
        }
        // The SDK imported however the attributes are written.
        let spaced = "<Project ToolsVersion=\"Current\" Sdk = \"Microsoft.NET.Sdk\"><Import Project=\"Extra.props\" Sdk = \"Other.Sdk\" Condition=\"'$(SDKToUse)' != ''\" /></Project>";
        assert!(!named(&[("A/A.csproj", spaced)]));
        let imports = |condition: &str| {
            format!(
                "<Project><Import Project=\"Sdk.props\" Sdk = \"Microsoft.NET.Sdk\" Condition=\"{condition}\" /><Import Project=\"Sdk.targets\" Sdk=\"Microsoft.NET.Sdk\" Condition=\"{condition}\" /></Project>"
            )
        };
        // Skipped without the property: named. Imported without it, or a condition this can't tell: not.
        for (condition, skipped) in [
            ("'$(SDKToUse)' != ''", true),
            ("'$(SDKToUse)' == 'Microsoft.NET.Sdk'", true),
            ("'' != '$(SDKToUse)'", true),
            ("'$(USE_CUSTOM_SDK)' == ''", false),
            ("'$(SDKToUse)' != 'Other'", false),
            ("'$(SDKToUse)' != '' and '$(Other)' != ''", false),
        ] {
            assert_eq!(named(&[("A/A.csproj", &imports(condition))]), skipped, "{condition}");
        }
    }

    #[test]
    fn the_nuget_need_names_projects_in_directories_that_propose_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(directory.path()).unwrap();
        let output = std::process::Command::new("git")
            .args(["init", "-q", "--template="])
            .current_dir(&root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let versioned = "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=\"Example\" Version=\"$(RELEASE_VERSION)\" /></ItemGroup></Project>";
        // The proposal restores every project, those under test/ and examples/ too, though they propose nothing.
        for (file, text) in [
            ("src/App/App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
            ("test/Hosting/Hosting.csproj", versioned),
            ("examples/Sample/Sample.csproj", versioned),
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let found = crate::explore::candidates(&crate::runtime::Runner::new(root.clone(), false), &root).unwrap();
        let nuget = found
            .iter()
            .find(|candidate| candidate["extractor"] == "nuget-dependencies")
            .unwrap_or_else(|| panic!("{found:?}"));
        let message = nuget["needs"][0]["message"].as_str().unwrap_or_else(|| panic!("{nuget}"));
        assert!(
            message.starts_with(
                "examples/Sample/Sample.csproj ($(RELEASE_VERSION)), test/Hosting/Hosting.csproj ($(RELEASE_VERSION)) can be restored only with"
            ),
            "{message}"
        );
    }
}
