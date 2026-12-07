//! The runtime of a .NET project's target framework, when its build runs the application it builds (to generate an
//! OpenAPI document): an SDK of a later .NET builds it, but doesn't include that runtime, so the build fails with "You
//! must install or update .NET to run this application".

use super::{BUILTINS, Version, built, executable, host_list};
use regex::Regex;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The package whose build step runs the application it builds, on its target framework's runtime, to write its
/// OpenAPI document, unless `OpenApiGenerateDocuments` is false.
const OPENAPI_AT_BUILD: &str = "Microsoft.Extensions.ApiDescription.Server";

/// Projects followed at most from a built project through its project references, transitively.
const MAX_PROJECTS: usize = 64;

/// What the .NET built-in `definition` of the project at `project`, in the checkout at `root`, needs installed to
/// build a project whose build runs the application it builds (generating an OpenAPI document), or one that
/// references such a project, which its build builds too (an Aspire AppHost referencing its web project): the target
/// framework's runtime, which an SDK of a later .NET doesn't provide. `None` when every runtime is there, when the
/// build runs nothing (or may not: a property it depends on is set to turn it off anywhere), when the definition only
/// restores or reads a snapshot or assembly, or when telling would mean running the checkout's own `dotnet` (or there
/// is none, which [`super::need`] reports).
pub(crate) fn runtime_need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    let id = definition["extractor"].as_str()?;
    if !BUILTINS.contains(&id) || id == "nuget-dependencies" || !crate::extractors::requires_trust(definition) {
        return None;
    }
    let inputs = &definition["inputs"];
    let dotnet = executable(root, inputs)?.ok()?;
    let checkout = root.canonicalize().ok()?;
    let base = project.canonicalize().ok()?;
    let mut installed: Option<Option<Vec<(String, String)>>> = None;
    built(id, inputs)?.into_iter().find_map(|file| {
        let start = project.join(&file);
        // The project built, then each project it references, nearest first: its build builds them too.
        let mut queue = VecDeque::from([(start.clone(), None::<String>)]);
        let mut seen = vec![start.canonicalize().ok()?];
        while let Some((path, via)) = queue.pop_front() {
            let Some(msbuild) = Msbuild::read(root, &path) else { continue };
            let directory = path.parent()?.to_owned();
            for reference in msbuild.project_references() {
                let referenced = directory.join(&reference);
                let Ok(canonical) = referenced.canonicalize() else { continue };
                if canonical.starts_with(&checkout) && !seen.contains(&canonical) && seen.len() < MAX_PROJECTS {
                    let shown = canonical.strip_prefix(&base).unwrap_or(&canonical).to_string_lossy().replace('\\', "/");
                    seen.push(canonical);
                    queue.push_back((referenced, Some(shown)));
                }
            }
            let off = msbuild.assignments("OpenApiGenerateDocuments").iter().any(|value| value.eq_ignore_ascii_case("false"));
            if off || !msbuild.references(OPENAPI_AT_BUILD) {
                continue;
            }
            let installed = installed.get_or_insert_with(|| runtimes(&dotnet)).as_deref()?;
            // `inputs.framework` builds only that one of the built project's several.
            let selected = via.is_none().then(|| inputs["framework"].as_str()).flatten();
            if let Some(missing) = missing(&msbuild, installed, selected) {
                let subject = match &via {
                    None => format!("{file} targets {}", missing.written),
                    Some(referenced) => format!(
                        "{file} references {referenced}, which its build builds; {referenced} targets {}",
                        missing.written
                    ),
                };
                let Missing { framework, major, minor, has, .. } = missing;
                // The ASP.NET Core runtime download includes Microsoft.AspNetCore.App; the .NET runtime's doesn't.
                let runtime = if framework == "Microsoft.AspNetCore.App" {
                    "ASP.NET Core runtime"
                } else {
                    "runtime"
                };
                let fails = "so .NET extraction fails with \"You must install or update .NET to run this application\"";
                return Some(format!(
                    "{subject}, and its build runs the application ({OPENAPI_AT_BUILD}, to generate its OpenAPI document) on the {framework} {major}.{minor} runtime, but {} has {has}, {fails}: install the .NET {major}.{minor} {runtime} or SDK (https://dotnet.microsoft.com/download/dotnet/{major}.{minor})",
                    dotnet.display()
                ));
            }
        }
        None
    })
}

/// A shared framework a project's target framework runs on that isn't installed.
struct Missing {
    /// The target framework, as written (`net10.0`).
    written: String,
    framework: &'static str,
    major: u64,
    minor: u64,
    /// What is installed of it instead.
    has: String,
}

/// The first shared framework one of the project's target frameworks (only `selected`, when set) runs on that isn't
/// among `installed`, as `dotnet --list-runtimes` lists them.
fn missing(msbuild: &Msbuild, installed: &[(String, String)], selected: Option<&str>) -> Option<Missing> {
    let mut frameworks = vec!["Microsoft.NETCore.App"];
    if msbuild.web() {
        frameworks.push("Microsoft.AspNetCore.App");
    }
    let major_roll = msbuild
        .assignments("RollForward")
        .iter()
        .any(|policy| policy.eq_ignore_ascii_case("Major") || policy.eq_ignore_ascii_case("LatestMajor"));
    msbuild
        .target_frameworks()
        .into_iter()
        .filter(|(written, ..)| selected.is_none_or(|selected| selected.eq_ignore_ascii_case(written)))
        .find_map(|(written, major, minor)| {
            let accepts = |version: &Version| (version.major == major && version.minor >= minor) || (major_roll && version.major > major);
            let framework = *frameworks.iter().find(|framework| {
                !installed
                    .iter()
                    .any(|(name, version)| name == *framework && Version::parse(version).is_some_and(|version| accepts(&version)))
            })?;
            let has: Vec<&str> = installed
                .iter()
                .filter(|(name, _)| name == framework)
                .map(|(_, version)| version.as_str())
                .collect();
            let has = if has.is_empty() {
                format!("no {framework} runtime")
            } else {
                format!("only {framework} {}", has.join(", "))
            };
            Some(Missing {
                written,
                framework,
                major,
                minor,
                has,
            })
        })
}

static ELEMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([A-Za-z_][\w.-]*)((?:\s[^<>]*?)?)/?>").expect("valid pattern"));
static ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"([A-Za-z_][\w.:-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("valid pattern"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?(?:-->|$)").expect("valid pattern"));

/// A project file with the `Directory.Build.props` and `Directory.Build.targets` MSBuild imports into it, in import
/// order, without their comments: the nearest of each at or above it in the checkout, and the next one above that
/// when the nearer one imports it.
struct Msbuild {
    texts: Vec<String>,
}

impl Msbuild {
    fn read(root: &Path, project: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(project).ok()?;
        let root = root.canonicalize().ok()?;
        let mut texts = imported(&root, project.parent()?, "Directory.Build.props");
        texts.push(text);
        texts.extend(imported(&root, project.parent()?, "Directory.Build.targets"));
        Some(Self {
            texts: texts.iter().map(|text| COMMENT.replace_all(text, "").into_owned()).collect(),
        })
    }

    /// Each value property `name` is assigned, in import order: the last applies unless a condition skips it.
    fn assignments(&self, name: &str) -> Vec<String> {
        let pattern = Regex::new(&format!(
            r"(?i)<{}(?:\s[^<>]*)?>([^<]*)</{}\s*>",
            regex::escape(name),
            regex::escape(name)
        ))
        .expect("valid pattern");
        self.texts
            .iter()
            .flat_map(|text| {
                pattern
                    .captures_iter(text)
                    .map(|found| found[1].trim().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The .NET (Core) target frameworks the last assignment names, with their major and minor version (`net10.0` is
    /// 10.0); none when it names another property.
    fn target_frameworks(&self) -> Vec<(String, u64, u64)> {
        let written = self
            .assignments("TargetFramework")
            .pop()
            .or_else(|| self.assignments("TargetFrameworks").pop())
            .filter(|value| !value.contains("$("));
        written
            .iter()
            .flat_map(|value| value.split(';'))
            .filter_map(|framework| {
                let framework = framework.trim();
                let version = framework
                    .strip_prefix("netcoreapp")
                    .or_else(|| framework.strip_prefix("net"))?
                    .split('-')
                    .next()?;
                let (major, minor) = version.split_once('.')?;
                Some((framework.to_owned(), major.parse().ok()?, minor.parse().ok()?))
            })
            .collect()
    }

    /// The attributes of each element named one of `names` (ignoring case), each name lowercased.
    fn elements(&self, names: &[&str]) -> Vec<Vec<(String, String)>> {
        self.texts
            .iter()
            .flat_map(|text| {
                ELEMENT
                    .captures_iter(text)
                    .map(|found| (found[1].to_owned(), found[2].to_owned()))
                    .collect::<Vec<_>>()
            })
            .filter(|(name, _)| names.iter().any(|wanted| wanted.eq_ignore_ascii_case(name)))
            .map(|(_, attributes)| {
                ATTRIBUTE
                    .captures_iter(&attributes)
                    .map(|found| {
                        let value = found.get(2).or_else(|| found.get(3)).map_or("", |value| value.as_str());
                        (found[1].to_ascii_lowercase(), value.to_owned())
                    })
                    .collect()
            })
            .collect()
    }

    /// The `Include` of each `ProjectReference`, relative to the project file's directory, with `/` separators.
    fn project_references(&self) -> Vec<String> {
        self.elements(&["ProjectReference"])
            .into_iter()
            .flat_map(|attributes| {
                attributes
                    .into_iter()
                    .filter(|(name, value)| name == "include" && !value.contains("$("))
                    .flat_map(|(_, value)| value.split(';').map(|item| item.trim().replace('\\', "/")).collect::<Vec<_>>())
            })
            .filter(|reference| !reference.is_empty())
            .collect()
    }

    /// Whether a `PackageReference` (or a central `GlobalPackageReference`) includes `package`.
    fn references(&self, package: &str) -> bool {
        self.elements(&["PackageReference", "GlobalPackageReference"])
            .iter()
            .any(|attributes| {
                attributes
                    .iter()
                    .any(|(name, value)| name == "include" && value.split(';').any(|item| item.trim().eq_ignore_ascii_case(package)))
            })
    }

    /// Whether it builds an ASP.NET Core application, which also runs on the ASP.NET Core shared framework: the web SDK,
    /// or a framework reference to it.
    fn web(&self) -> bool {
        let sdk = self.elements(&["Project", "Sdk", "Import"]).iter().any(|attributes| {
            attributes.iter().any(|(name, value)| {
                (name == "sdk" || name == "name") && value.split(';').any(|sdk| sdk.trim().starts_with("Microsoft.NET.Sdk.Web"))
            })
        });
        sdk || self.elements(&["FrameworkReference"]).iter().any(|attributes| {
            attributes
                .iter()
                .any(|(name, value)| name == "include" && value.eq_ignore_ascii_case("Microsoft.AspNetCore.App"))
        })
    }
}

/// The `name` files MSBuild imports for a project in `directory`, outermost first: the nearest at or above it within
/// `root`, and each further one above that the one below it imports.
fn imported(root: &Path, directory: &Path, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut from: Option<PathBuf> = Some(directory.to_owned());
    while let Some(start) = from.take() {
        let Some(file) = start
            .ancestors()
            .take_while(|directory| directory.canonicalize().is_ok_and(|directory| directory.starts_with(root)))
            .map(|directory| directory.join(name))
            .find(|file| file.is_file())
        else {
            break;
        };
        let Ok(text) = std::fs::read_to_string(&file) else { break };
        // `<Import Project="$([MSBuild]::GetPathOfFileAbove('Directory.Build.props', '$(MSBuildThisFileDirectory)../'))" />`
        let continues = ELEMENT
            .captures_iter(&COMMENT.replace_all(&text, ""))
            .any(|found| found[1].eq_ignore_ascii_case("Import") && found[2].contains(name));
        found.push(text);
        if continues {
            from = file.parent().and_then(Path::parent).map(Path::to_owned);
        }
    }
    found.reverse();
    found
}

/// The shared frameworks `dotnet --list-runtimes` reports, as (name, version), or `None` when it can't tell.
fn runtimes(dotnet: &Path) -> Option<Vec<(String, String)>> {
    let output = host_list(dotnet, "--list-runtimes")?;
    Some(
        output
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let (name, version) = (words.next()?, words.next()?);
                Version::parse(version).map(|_| (name.to_owned(), version.to_owned()))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// A `dotnet` that lists `sdks` and `runtimes`, as `dotnet --list-sdks` and `--list-runtimes` print them.
    #[cfg(unix)]
    fn fake_dotnet(directory: &std::path::Path, sdks: &str, runtimes: &[&str]) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dotnet = directory.join("dotnet");
        let runtimes: String = runtimes
            .iter()
            .map(|runtime| format!("echo '{runtime} [/opt/dotnet/shared]'\n"))
            .collect();
        std::fs::write(
            &dotnet,
            format!("#!/bin/sh\ncase \"$1\" in\n--list-sdks) echo '{sdks} [/opt/dotnet/sdk]';;\n--list-runtimes)\n{runtimes};;\nesac\n"),
        )
        .unwrap();
        std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
        dotnet
    }

    #[cfg(unix)]
    #[test]
    fn a_build_that_runs_the_application_needs_its_target_frameworks_runtime() {
        let tools = tempfile::tempdir().unwrap();
        let later = tools.path().join("later");
        let both = tools.path().join("both");
        std::fs::create_dir_all(&later).unwrap();
        std::fs::create_dir_all(&both).unwrap();
        let later = fake_dotnet(
            &later,
            "11.0.100",
            &["Microsoft.AspNetCore.App 11.0.0", "Microsoft.NETCore.App 11.0.0"],
        );
        let both = fake_dotnet(
            &both,
            "11.0.100",
            &[
                "Microsoft.AspNetCore.App 10.0.3",
                "Microsoft.NETCore.App 10.0.3",
                "Microsoft.NETCore.App 11.0.0",
            ],
        );
        let root = tempfile::tempdir().unwrap();
        let checkout = root.path();
        std::fs::create_dir_all(checkout.join("src/Web")).unwrap();
        std::fs::write(
            checkout.join("Directory.Build.props"),
            "<Project><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>",
        )
        .unwrap();
        let web = |references: &str| {
            std::fs::write(
                checkout.join("src/Web/Web.csproj"),
                format!("<Project Sdk=\"Microsoft.NET.Sdk.Web\"><ItemGroup>{references}</ItemGroup></Project>"),
            )
            .unwrap();
        };
        let need = |extractor: &str, dotnet: &std::path::Path| {
            let inputs = match extractor {
                "nuget-dependencies" => json!({"projects": ["src/Web/Web.csproj"], "dotnet": dotnet.display().to_string()}),
                _ => json!({"project": "src/Web/Web.csproj", "dotnet": dotnet.display().to_string()}),
            };
            super::runtime_need(checkout, checkout, &json!({"extractor": extractor, "inputs": inputs}))
        };
        let openapi = "<PackageReference Include=\"Microsoft.Extensions.ApiDescription.Server\" />";
        web(openapi);
        for extractor in ["dotnet-di", "dotnet-public-api", "efcore-schema"] {
            let missing = need(extractor, &later).unwrap_or_else(|| panic!("{extractor}"));
            assert!(
                missing.starts_with(
                    "src/Web/Web.csproj targets net10.0, and its build runs the application (Microsoft.Extensions.ApiDescription.Server"
                ),
                "{missing}"
            );
            assert!(missing.contains("Microsoft.NETCore.App 10.0 runtime, but"), "{missing}");
            assert!(missing.contains("has only Microsoft.NETCore.App 11.0.0"), "{missing}");
            assert!(missing.contains("install the .NET 10.0 runtime or SDK"), "{missing}");
        }
        // A project that references it builds it too, as an Aspire AppHost builds its web project, however the
        // reference's path is written.
        std::fs::create_dir_all(checkout.join("src/AppHost")).unwrap();
        std::fs::write(
            checkout.join("src/AppHost/AppHost.csproj"),
            "<Project Sdk=\"Aspire.AppHost.Sdk/13.0.0\"><ItemGroup><ProjectReference Include=\"..\\Web\\Web.csproj\" /></ItemGroup></Project>",
        )
        .unwrap();
        let apphost = |dotnet: &std::path::Path| {
            let inputs = json!({"project": "src/AppHost/AppHost.csproj", "dotnet": dotnet.display().to_string()});
            super::runtime_need(checkout, checkout, &json!({"extractor": "dotnet-public-api", "inputs": inputs}))
        };
        let missing = apphost(&later).unwrap();
        assert!(
            missing.starts_with(
                "src/AppHost/AppHost.csproj references src/Web/Web.csproj, which its build builds; src/Web/Web.csproj targets net10.0, and its build runs the application"
            ),
            "{missing}"
        );
        assert!(missing.contains("install the .NET 10.0 runtime or SDK"), "{missing}");
        assert_eq!(apphost(&both), None);
        // A restore runs nothing, and an installed 10.0 runtime is enough.
        assert_eq!(need("nuget-dependencies", &later), None);
        assert_eq!(need("dotnet-di", &both), None);
        // An ASP.NET Core application needs that shared framework too.
        let aspnet = fake_dotnet(tools.path(), "11.0.100", &["Microsoft.NETCore.App 10.0.3"]);
        let missing = need("dotnet-di", &aspnet).unwrap();
        assert!(missing.contains("no Microsoft.AspNetCore.App runtime"), "{missing}");
        assert!(missing.contains("install the .NET 10.0 ASP.NET Core runtime or SDK"), "{missing}");
        // A build that runs nothing, or that doesn't generate the document, doesn't need it.
        web("<PackageReference Include=\"Swashbuckle.AspNetCore\" />");
        assert_eq!(need("dotnet-di", &later), None);
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><OpenApiGenerateDocuments>false</OpenApiGenerateDocuments></PropertyGroup><ItemGroup>"
        ));
        assert_eq!(need("dotnet-di", &later), None);
        // A target file that turns generation off, however the project sets it.
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><OpenApiGenerateDocuments>true</OpenApiGenerateDocuments></PropertyGroup><ItemGroup>"
        ));
        std::fs::write(
            checkout.join("Directory.Build.targets"),
            "<Project><PropertyGroup><OpenApiGenerateDocuments>false</OpenApiGenerateDocuments></PropertyGroup></Project>",
        )
        .unwrap();
        assert_eq!(need("dotnet-di", &later), None);
        std::fs::remove_file(checkout.join("Directory.Build.targets")).unwrap();
        // References however they are quoted and spaced, but not those commented out.
        web("<PackageReference Include = 'Microsoft.Extensions.ApiDescription.Server' Version='10.0.0' />");
        assert!(need("dotnet-di", &later).is_some());
        web(&format!("<!-- {openapi} -->"));
        assert_eq!(need("dotnet-di", &later), None);
        // Only the selected framework of several is built.
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><TargetFrameworks>net10.0;net11.0</TargetFrameworks></PropertyGroup><ItemGroup>"
        ));
        std::fs::write(checkout.join("Directory.Build.props"), "<Project />").unwrap();
        let only = |framework: &str| {
            let inputs = json!({"project": "src/Web/Web.csproj", "framework": framework, "dotnet": later.display().to_string()});
            super::runtime_need(checkout, checkout, &json!({"extractor": "dotnet-di", "inputs": inputs}))
        };
        assert_eq!(only("net11.0"), None);
        assert!(only("net10.0").is_some());
        // MSBuild imports the nearest Directory.Build.props, and one above it only when that imports it.
        web("");
        std::fs::write(
            checkout.join("Directory.Build.props"),
            format!("<Project><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup>{openapi}</ItemGroup></Project>"),
        )
        .unwrap();
        assert!(need("dotnet-di", &later).is_some());
        std::fs::write(checkout.join("src/Directory.Build.props"), "<Project />").unwrap();
        assert_eq!(need("dotnet-di", &later), None);
        std::fs::write(
            checkout.join("src/Directory.Build.props"),
            "<Project>\n  <Import Project=\"$([MSBuild]::GetPathOfFileAbove('Directory.Build.props', '$(MSBuildThisFileDirectory)../'))\" />\n</Project>",
        )
        .unwrap();
        assert!(need("dotnet-di", &later).is_some());
        std::fs::remove_file(checkout.join("src/Directory.Build.props")).unwrap();
        // An application that rolls forward to a later major version runs on .NET 11.
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><RollForward>LatestMajor</RollForward></PropertyGroup><ItemGroup>"
        ));
        assert_eq!(need("dotnet-di", &later), None);
    }
}
