//! The runtime of a .NET project's target framework, when its build runs the application it builds (to generate an
//! OpenAPI document): an SDK of a later .NET builds it, but doesn't include that runtime, so the build fails with "You
//! must install or update .NET to run this application".

use super::{BUILTINS, Version, built, executable, host_list};
use serde_json::Value;
use std::path::Path;

/// Packages whose build step runs the application it builds, on its target framework's runtime, and what for.
const RUN_AT_BUILD: [(&str, &str); 2] = [
    ("Microsoft.Extensions.ApiDescription.Server", "to generate its OpenAPI document"),
    ("NSwag.MSBuild", "to generate its OpenAPI document or client"),
];

/// What the .NET built-in `definition` of the project at `project`, in the checkout at `root`, needs installed to
/// build a project whose build runs the application it builds (generating an OpenAPI document): the target
/// framework's runtime, which an SDK of a later .NET doesn't provide. `None` when every runtime is there, when the
/// build runs nothing, when the definition only restores or reads a snapshot or assembly, or when telling would mean
/// running the checkout's own `dotnet` (or there is none, which [`need`] reports).
pub(crate) fn runtime_need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    let id = definition["extractor"].as_str()?;
    if !BUILTINS.contains(&id) || id == "nuget-dependencies" || !crate::extractors::requires_trust(definition) {
        return None;
    }
    let dotnet = executable(root, &definition["inputs"])?.ok()?;
    built(id, &definition["inputs"])?.into_iter().find_map(|file| {
        let path = project.join(&file);
        let msbuild = Msbuild::read(root, &path)?;
        let (package, purpose) = RUN_AT_BUILD.iter().find(|(package, _)| {
            msbuild.references(package)
                && !(package.starts_with("Microsoft.Extensions.ApiDescription")
                    && msbuild.property("OpenApiGenerateDocuments").is_some_and(|value| value.eq_ignore_ascii_case("false")))
        })?;
        let mut frameworks = vec!["Microsoft.NETCore.App"];
        if msbuild.web() {
            frameworks.push("Microsoft.AspNetCore.App");
        }
        let installed = runtimes(&dotnet)?;
        let major_roll = msbuild
            .property("RollForward")
            .is_some_and(|policy| policy.eq_ignore_ascii_case("Major") || policy.eq_ignore_ascii_case("LatestMajor"));
        msbuild.target_frameworks().into_iter().find_map(|(written, major, minor)| {
            let accepts = |version: &Version| {
                (version.major == major && version.minor >= minor) || (major_roll && version.major > major)
            };
            let missing = frameworks.iter().find(|framework| {
                !installed
                    .iter()
                    .any(|(name, version)| name == *framework && Version::parse(version).is_some_and(|version| accepts(&version)))
            })?;
            let has: Vec<&str> = installed
                .iter()
                .filter(|(name, _)| name == missing)
                .map(|(_, version)| version.as_str())
                .collect();
            let has = if has.is_empty() {
                format!("no {missing} runtime")
            } else {
                format!("only {missing} {}", has.join(", "))
            };
            Some(format!(
                "{file} targets {written}, and its build runs the application ({package}, {purpose}) on the {missing} {major}.{minor} runtime, but {} has {has}, so .NET extraction fails with \"You must install or update .NET to run this application\": install the .NET {major}.{minor} runtime or SDK (https://dotnet.microsoft.com/download/dotnet/{major}.{minor})",
                dotnet.display()
            ))
        })
    })
}

/// A project file and the `Directory.Build.props` and `Directory.Build.targets` files at or above it in the checkout,
/// nearest first, which MSBuild imports into it.
struct Msbuild {
    texts: Vec<String>,
}

impl Msbuild {
    fn read(root: &Path, project: &Path) -> Option<Self> {
        let mut texts = vec![std::fs::read_to_string(project).ok()?];
        let root = root.canonicalize().ok()?;
        for directory in project.parent()?.ancestors() {
            if !directory.canonicalize().is_ok_and(|directory| directory.starts_with(&root)) {
                break;
            }
            for name in ["Directory.Build.props", "Directory.Build.targets"] {
                texts.extend(std::fs::read_to_string(directory.join(name)).ok());
            }
        }
        Some(Self { texts })
    }

    /// The value of property `name` where it is first set, unless it names another property.
    fn property(&self, name: &str) -> Option<String> {
        let open = format!("<{name}>");
        self.texts.iter().find_map(|text| {
            let value = text.split(&open).nth(1)?.split('<').next()?.trim();
            (!value.is_empty() && !value.contains("$(")).then(|| value.to_owned())
        })
    }

    /// The .NET (Core) target frameworks, as written with their major and minor version: `net10.0` is 10.0.
    fn target_frameworks(&self) -> Vec<(String, u64, u64)> {
        let written = self.property("TargetFramework").or_else(|| self.property("TargetFrameworks"));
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

    /// Whether a `PackageReference` (or a central `GlobalPackageReference`) includes `package`.
    fn references(&self, package: &str) -> bool {
        let quoted = format!("\"{}\"", package.to_ascii_lowercase());
        self.texts.iter().any(|text| {
            text.split('<').any(|element| {
                let element = element.to_ascii_lowercase();
                (element.starts_with("packagereference") || element.starts_with("globalpackagereference"))
                    && element
                        .split('>')
                        .next()
                        .is_some_and(|attributes| attributes.contains(&format!("include={quoted}")))
            })
        })
    }

    /// Whether it builds an ASP.NET Core application, which also runs on the ASP.NET Core shared framework.
    fn web(&self) -> bool {
        self.texts
            .iter()
            .any(|text| text.contains("Microsoft.NET.Sdk.Web") || text.contains("Include=\"Microsoft.AspNetCore.App\""))
    }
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
        // A restore runs nothing, and an installed 10.0 runtime is enough.
        assert_eq!(need("nuget-dependencies", &later), None);
        assert_eq!(need("dotnet-di", &both), None);
        // An ASP.NET Core application needs that shared framework too.
        let aspnet = fake_dotnet(tools.path(), "11.0.100", &["Microsoft.NETCore.App 10.0.3"]);
        assert!(need("dotnet-di", &aspnet).unwrap().contains("no Microsoft.AspNetCore.App runtime"));
        // A build that runs nothing, or that doesn't generate the document, doesn't need it.
        web("<PackageReference Include=\"Swashbuckle.AspNetCore\" />");
        assert_eq!(need("dotnet-di", &later), None);
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><OpenApiGenerateDocuments>false</OpenApiGenerateDocuments></PropertyGroup><ItemGroup>"
        ));
        assert_eq!(need("dotnet-di", &later), None);
        // An application that rolls forward to a later major version runs on .NET 11.
        web(&format!(
            "{openapi}</ItemGroup><PropertyGroup><RollForward>LatestMajor</RollForward></PropertyGroup><ItemGroup>"
        ));
        assert_eq!(need("dotnet-di", &later), None);
    }
}
