//! What a project's MSBuild files say, read as text: a project file with the `Directory.Build.props` and
//! `Directory.Build.targets` imported around it.

use regex::Regex;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static ELEMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([A-Za-z_][\w.-]*)((?:\s[^<>]*?)?)/?>").expect("valid pattern"));
static ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"([A-Za-z_][\w.:-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("valid pattern"));
/// An `ItemGroup`: its attributes and its content.
static ITEM_GROUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<ItemGroup(\s[^<>]*)?>(.*?)</ItemGroup\s*>").expect("valid pattern"));
static CHOOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<Choose[\s>].*?</Choose\s*>").expect("valid pattern"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?(?:-->|$)").expect("valid pattern"));

/// The most projects [`Msbuild::built`] follows.
const MAX_BUILT: usize = 64;

/// A project file with the `Directory.Build.props` and `Directory.Build.targets` MSBuild imports into it, in import
/// order, without their comments: the nearest of each at or above it in the checkout, and the next one above that
/// when the nearer one imports it.
pub(crate) struct Msbuild {
    texts: Vec<String>,
}

impl Msbuild {
    /// The project file `project` in the checkout at `root`, with what it imports.
    pub(crate) fn read(root: &Path, project: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(project).ok()?;
        let root = root.canonicalize().ok()?;
        let mut texts = imported(&root, project.parent()?, "Directory.Build.props");
        texts.push(text);
        texts.extend(imported(&root, project.parent()?, "Directory.Build.targets"));
        Some(Self {
            texts: texts.iter().map(|text| COMMENT.replace_all(text, "").into_owned()).collect(),
        })
    }

    /// The project file `project` and each project a build of it builds too, through the project references no
    /// condition applies to ([`Msbuild::project_references`]), transitively and nearest first: each project's
    /// canonical path, with what it says. Only projects in the checkout at `root`, and at most [`MAX_BUILT`].
    pub(crate) fn built(root: &Path, project: &Path) -> Vec<(PathBuf, Self)> {
        let (Ok(checkout), Ok(start)) = (root.canonicalize(), project.canonicalize()) else {
            return Vec::new();
        };
        let mut seen = vec![start.clone()];
        let mut queue = VecDeque::from([start]);
        let mut found = Vec::new();
        while let Some(path) = queue.pop_front() {
            let Some(msbuild) = Self::read(root, &path) else { continue };
            let directory = path.parent().map(Path::to_owned).unwrap_or_default();
            for reference in msbuild.project_references() {
                let Ok(canonical) = directory.join(&reference).canonicalize() else {
                    continue;
                };
                if canonical.starts_with(&checkout) && !seen.contains(&canonical) && seen.len() < MAX_BUILT {
                    seen.push(canonical.clone());
                    queue.push_back(canonical);
                }
            }
            found.push((path, msbuild));
        }
        found
    }

    /// Each value property `name` is assigned, in import order: the last applies unless a condition skips it.
    pub(super) fn assignments(&self, name: &str) -> Vec<String> {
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
    pub(super) fn target_frameworks(&self) -> Vec<(String, u64, u64)> {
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

    /// The `Include` of each `ProjectReference`, relative to the project file's directory, with `/` separators: those
    /// no condition (its own or its item group's) applies to, which every build builds.
    pub(crate) fn project_references(&self) -> Vec<String> {
        let mut found = Vec::new();
        for text in &self.texts {
            // A `Choose`'s item groups apply only when its `When` does.
            let text = CHOOSE.replace_all(text, "");
            for group in ITEM_GROUP.captures_iter(&text) {
                if group
                    .get(1)
                    .is_some_and(|attributes| attributes.as_str().to_ascii_lowercase().contains("condition"))
                {
                    continue;
                }
                for element in ELEMENT.captures_iter(&group[2]) {
                    if !element[1].eq_ignore_ascii_case("ProjectReference") {
                        continue;
                    }
                    let attributes: Vec<(String, String)> = ATTRIBUTE
                        .captures_iter(&element[2])
                        .map(|found| {
                            let value = found.get(2).or_else(|| found.get(3)).map_or("", |value| value.as_str());
                            (found[1].to_ascii_lowercase(), value.to_owned())
                        })
                        .collect();
                    if attributes.iter().any(|(name, _)| name == "condition") {
                        continue;
                    }
                    let includes = attributes
                        .iter()
                        .filter(|(name, value)| name == "include" && !value.contains("$("))
                        .flat_map(|(_, value)| value.split(';').map(|item| item.trim().replace('\\', "/")).collect::<Vec<_>>());
                    found.extend(includes.filter(|reference| !reference.is_empty()));
                }
            }
        }
        found
    }

    /// Whether a `PackageReference` (or a central `GlobalPackageReference`) includes `package`.
    pub(crate) fn references(&self, package: &str) -> bool {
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
    pub(super) fn web(&self) -> bool {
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
