//! Terraform proposals depend on whether a plan can run: `terraform-infrastructure`
//! plans a root configuration, and `terraform-modules` reads modules that have
//! none, such as a reusable module library. A directory is a root configuration
//! when its `.tf` files configure a backend, HCP Terraform or a provider, or it
//! holds `.tfvars` files; a reusable module leaves all of these to its caller.
//! Examples and tests are not considered (explore ignores them), so a module
//! library whose examples configure providers still gets `terraform-modules`.

use std::path::Path;

const INFRASTRUCTURE: &str = "terraform-infrastructure";
const MODULES: &str = "terraform-modules";

/// Bytes of each `.tf` file read at most.
const MAX_READ: u64 = 1024 * 1024;

/// Whether `extractor` is a Terraform extractor that doesn't suit the project
/// in the repository at `root`, whose files are `files` (relative to it).
pub(super) fn excluded(extractor: &str, root: &Path, files: &[String]) -> bool {
    match extractor {
        INFRASTRUCTURE => !plannable(root, files),
        MODULES => plannable(root, files),
        _ => false,
    }
}

/// Whether any directory of the project is a root configuration a plan can run in.
fn plannable(root: &Path, files: &[String]) -> bool {
    let project = crate::project::directory(root);
    files.iter().any(|file| {
        file.ends_with(".tfvars")
            || file.ends_with(".tfvars.json")
            || (file.ends_with(".tf")
                && read(&project.join(file)).is_some_and(|text| projections_extractor_catalog::configures_terraform_root(&text)))
    })
}

/// The start of a regular file, never following a symbolic link: a FIFO or
/// device in the checkout would block discovery.
fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    if !std::fs::symlink_metadata(path).ok()?.file_type().is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_READ).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::excluded;
    use std::fs;

    #[test]
    fn a_plan_needs_a_root_configuration_and_modules_need_none() {
        let root = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        // A module library: required providers and resources, no backend or provider configuration.
        write(
            "versions.tf",
            "terraform {\n  required_providers {\n    aws = { source = \"hashicorp/aws\" }\n  }\n}\n",
        );
        write("main.tf", "resource \"aws_vpc\" \"this\" {\n  cidr_block = var.cidr\n}\n");
        write("modules/flow-log/main.tf", "resource \"aws_flow_log\" \"this\" {}\n");
        let library = files(&["main.tf", "modules/flow-log/main.tf", "versions.tf"]);
        assert!(excluded("terraform-infrastructure", root.path(), &library));
        assert!(!excluded("terraform-modules", root.path(), &library));
        assert!(!excluded("code-statistics", root.path(), &library));

        // A deployment: a backend, a provider configuration or variable files.
        for (file, text) in [
            (
                "infra/backend.tf",
                "terraform {\n  backend \"s3\" {\n    bucket = \"state\"\n  }\n}\n",
            ),
            ("infra/providers.tf", "provider \"aws\" {\n  region = \"us-east-1\"\n}\n"),
            ("infra/prod.tfvars", "region = \"us-east-1\"\n"),
        ] {
            write(file, text);
            let mut deployment = library.clone();
            deployment.push(file.to_owned());
            assert!(!excluded("terraform-infrastructure", root.path(), &deployment), "{file}");
            assert!(excluded("terraform-modules", root.path(), &deployment), "{file}");
        }
    }
}
