//! The Swift packages a target uses: its package product dependencies and
//! the packages they come from.

use crate::project::{Project, normalize};
use projections_extractor_sdk::Context;
use projections_extractor_swift_support::manifest::{Requirement, identity};
use serde_json::{Map, Value};

#[derive(Clone)]
pub(crate) struct Package {
    pub identity: String,
    /// `repository` or `local`.
    pub source: &'static str,
    /// The repository URL, or the local package's project-relative directory.
    pub location: String,
    pub requirement: Option<String>,
}

pub(crate) struct ProductDependency {
    pub product: String,
    /// The package it comes from, if known. A local product without a package
    /// reference may be attributed by its name.
    pub package: Option<Package>,
    /// Whether an unbound product may be attributed by its name.
    pub infer_local: bool,
}

pub(crate) fn products(cx: &Context, project: &Project, target: &Map<String, Value>) -> Vec<ProductDependency> {
    project
        .each(target, "packageProductDependencies")
        .filter_map(|(_, dependency)| {
            let product = dependency.get("productName")?.as_str()?.to_owned();
            let reference = project.follow(dependency, "package").map(|(_, reference)| reference);
            let package = reference.and_then(|reference| package(cx, project, reference));
            // An explicit package reference, even one that can't be read, must not be rebound to a different package
            // of the same product name: only a product listed without one is attributed by its name.
            let infer_local = !dependency.contains_key("package");
            Some(ProductDependency {
                product,
                package,
                infer_local,
            })
        })
        .collect()
}

fn package(cx: &Context, project: &Project, reference: &Map<String, Value>) -> Option<Package> {
    match reference.get("isa")?.as_str()? {
        "XCRemoteSwiftPackageReference" => {
            let url = reference.get("repositoryURL")?.as_str()?;
            let requirement = reference.get("requirement").and_then(Value::as_object).and_then(requirement);
            Some(Package {
                identity: identity(url),
                source: "repository",
                location: url.to_owned(),
                requirement,
            })
        }
        "XCLocalSwiftPackageReference" => {
            let path = reference.get("relativePath")?.as_str()?;
            let location = local_folder(cx, project, path)?;
            Some(Package {
                identity: identity(path),
                source: "local",
                location,
                requirement: None,
            })
        }
        _ => None,
    }
}

pub(crate) fn local_references(project: &Project) -> impl Iterator<Item = &str> {
    project
        .references("XCLocalSwiftPackageReference")
        .filter_map(|reference| reference.get("relativePath")?.as_str())
}

/// A local package folder relative to its project, only when the SDK can resolve it within the repository.
pub(crate) fn local_folder(cx: &Context, project: &Project, relative: &str) -> Option<String> {
    if std::path::Path::new(relative).has_root() {
        return None;
    }
    let folder = crate::join(&project.source_root, relative);
    cx.repository_path(&folder).ok()?;
    Some(normalize(&folder))
}

/// A package reference's requirement, as SwiftPM describes it.
fn requirement(requirement: &Map<String, Value>) -> Option<String> {
    let field = |name: &str| requirement.get(name).and_then(Value::as_str);
    let parsed = match field("kind")? {
        "upToNextMajorVersion" => Requirement::up_to_next_major(field("minimumVersion")?).ok()?,
        "upToNextMinorVersion" => Requirement::up_to_next_minor(field("minimumVersion")?).ok()?,
        "exactVersion" => Requirement::exact(field("version")?).ok()?,
        "versionRange" => Requirement::half_open(field("minimumVersion")?, field("maximumVersion")?).ok()?,
        "branch" => Requirement::Branch(field("branch")?.to_owned()),
        "revision" => Requirement::Revision(field("revision")?.to_owned()),
        _ => return None,
    };
    parsed.describe()
}
