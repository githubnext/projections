//! Terraform proposals depend on whether a plan can run: `terraform-infrastructure`
//! plans a root configuration, and `terraform-modules` reads modules that have
//! none, such as a reusable module library. A directory is a root configuration
//! when its `.tf` files configure a backend, HCP Terraform or a provider, or it
//! holds `.tfvars` files; a reusable module leaves all of these to its caller.
//! Examples and tests are not considered (explore ignores them), so a module
//! library whose examples configure providers still gets `terraform-modules`.
//!
//! A `terraform-infrastructure` proposal plans its root configuration's directory
//! (`inputs.directory`) rather than reading the template's placeholder plan file,
//! which no repository has, and says what that plan needs: a directory to choose
//! when there are several, and `terraform init` run in it.

use super::policies::{Match, Policy, Scan, configuration};
use super::steps::Toolchain;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const INFRASTRUCTURE: &str = "terraform-infrastructure";
const MODULES: &str = "terraform-modules";

/// `terraform-infrastructure` proposed where a plan can run, with its roots; `terraform-modules` where none can.
pub(super) const POLICIES: &[Policy] = &[
    Policy::template(INFRASTRUCTURE)
        .applies(plannable_as_needed)
        .prepare(|definition, scan, _, _| configuration(prepare(definition, scan.id, scan.root, scan.listing.files)))
        .toolchain(Toolchain::Terraform),
    Policy::template(MODULES).applies(plannable_as_needed),
];

/// Whether the project is plannable as the extractor needs ([`excluded`]).
fn plannable_as_needed(scan: &Scan, _: &[Match]) -> bool {
    !excluded(scan.id, scan.root, scan.listing.files)
}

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
    files.iter().any(|file| variables(file) || configures(root, file))
}

/// Whether `file` is a Terraform variables file.
fn variables(file: &str) -> bool {
    file.ends_with(".tfvars") || file.ends_with(".tfvars.json")
}

/// Whether `file`, in the project at `root`, is a `.tf` file that configures a root module.
fn configures(root: &Path, file: &str) -> bool {
    file.ends_with(".tf")
        && read(&crate::project::directory(root).join(file))
            .is_some_and(|text| projections_extractor_catalog::configures_terraform_root(&text))
}

/// Prepares a `terraform-infrastructure` proposal for the project in the repository at `root`, whose files are
/// `files`: plans its one root configuration's directory, and returns what that needs. Nothing for any other extractor.
pub(super) fn prepare(definition: &mut Value, extractor: &str, root: &Path, files: &[String]) -> Vec<Value> {
    if extractor != INFRASTRUCTURE {
        return Vec::new();
    }
    if let Some(inputs) = definition["inputs"].as_object_mut() {
        inputs.remove("planJsonPath");
    }
    // Planning asks the providers' clouds, a live service, which the definition says itself
    // ([`crate::network::declared`]).
    definition["execution"]["network"] = json!(true);
    let directory = |file: &String| file.rsplit_once('/').map_or(".".to_owned(), |(directory, _)| directory.to_owned());
    // The directories with Terraform configuration; of them, those a root module's configuration or variables are in.
    let configured: BTreeSet<String> = files.iter().filter(|file| file.ends_with(".tf")).map(directory).collect();
    let mut roots: BTreeSet<String> = files
        .iter()
        .filter(|file| configures(root, file) || (variables(file) && configured.contains(&directory(file))))
        .map(directory)
        .collect();
    // Variables files beside no configuration (`environments/prod.tfvars`) leave the one configured directory.
    if roots.is_empty() && configured.len() == 1 {
        roots = configured;
    }
    let alternative = "or set inputs.planJsonPath to a `terraform show -json` of a saved plan";
    let only = match roots.len() {
        1 => roots.pop_first().unwrap_or_default(),
        _ => {
            let listed: Vec<String> = roots.into_iter().take(5).collect();
            return vec![json!({"kind": "configuration", "message": format!(
                "several root configurations ({}): set inputs.directory to the one to plan, and inputs.planArguments to its -var-file arguments, {alternative}",
                listed.join(", "))})];
        }
    };
    if only != "." {
        definition["inputs"]["directory"] = json!(only);
    }
    let mut needs = Vec::new();
    if !crate::project::directory(root).join(&only).join(".terraform").is_dir() {
        needs.push(json!({"kind": "install", "message": format!(
            "run `terraform init` in {only}: the plan uses the providers and modules it installs")}));
    }
    // Terraform loads only `terraform.tfvars` and `*.auto.tfvars` in its directory by itself.
    let unloaded: Vec<&String> = files
        .iter()
        .filter(|file| variables(file) && (directory(file) != only || !automatic(file)))
        .take(5)
        .collect();
    if !unloaded.is_empty() {
        needs.push(json!({"kind": "configuration", "message": format!(
            "a plan doesn't load {} by itself: to plan with one, add its -var-file argument to inputs.planArguments",
            unloaded.iter().map(|file| file.as_str()).collect::<Vec<_>>().join(", "))}));
    }
    needs.push(json!({"kind": "configuration", "message": format!(
        "the plan runs Terraform with the backend and provider credentials it needs: grant their environment variables in execution.environment, {alternative}")}));
    needs
}

/// Whether Terraform loads the variables `file` by itself, from the directory it plans in.
fn automatic(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    matches!(name, "terraform.tfvars" | "terraform.tfvars.json") || name.ends_with(".auto.tfvars") || name.ends_with(".auto.tfvars.json")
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
    use super::{excluded, prepare};
    use serde_json::json;
    use std::fs;

    #[test]
    fn a_plan_runs_in_the_root_configuration_never_a_placeholder_file() {
        let root = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let template = || json!({"id": "terraform-infrastructure", "inputs": {"planJsonPath": ".projections/inputs/terraform.json"}});
        write("infra/providers.tf", "provider \"aws\" {\n  region = \"us-east-1\"\n}\n");
        write("modules/vpc/main.tf", "resource \"aws_vpc\" \"this\" {}\n");
        let one = files(&["infra/providers.tf", "modules/vpc/main.tf"]);
        let mut definition = template();
        let needs = prepare(&mut definition, "terraform-infrastructure", root.path(), &one);
        assert_eq!(definition["inputs"], json!({"directory": "infra"}));
        assert_eq!(needs[0]["kind"], "install", "{needs:?}");
        assert!(
            needs[0]["message"].as_str().unwrap().contains("`terraform init` in infra"),
            "{needs:?}"
        );
        assert_eq!(needs[1]["kind"], "configuration");
        // Once initialized, only its credentials are left to configure.
        fs::create_dir_all(root.path().join("infra/.terraform")).unwrap();
        let needs = prepare(&mut template(), "terraform-infrastructure", root.path(), &one);
        assert_eq!(needs.len(), 1, "{needs:?}");

        // Several root configurations: the one to plan is the user's to choose.
        write("prod/backend.tf", "terraform {\n  backend \"s3\" {}\n}\n");
        let mut definition = template();
        let needs = prepare(
            &mut definition,
            "terraform-infrastructure",
            root.path(),
            &files(&["infra/providers.tf", "prod/backend.tf"]),
        );
        assert_eq!(definition["inputs"], json!({}));
        assert!(needs[0]["message"].as_str().unwrap().contains("(infra, prod)"), "{needs:?}");
        // A configuration with variables beside it is a root too, though it configures no provider.
        write("staging/main.tf", "resource \"aws_vpc\" \"this\" {}\n");
        let needs = prepare(
            &mut template(),
            "terraform-infrastructure",
            root.path(),
            &files(&["infra/providers.tf", "staging/main.tf", "staging/terraform.tfvars"]),
        );
        assert!(needs[0]["message"].as_str().unwrap().contains("(infra, staging)"), "{needs:?}");

        // Variables beside no configuration leave the one configured directory, and need passing to the plan.
        write("main.tf", "resource \"aws_vpc\" \"this\" {}\n");
        let mut definition = template();
        let needs = prepare(
            &mut definition,
            "terraform-infrastructure",
            root.path(),
            &files(&["environments/prod.tfvars", "main.tf"]),
        );
        assert_eq!(definition["inputs"], json!({}));
        let messages: Vec<&str> = needs.iter().map(|need| need["message"].as_str().unwrap()).collect();
        assert!(
            messages[1].starts_with("a plan doesn't load environments/prod.tfvars by itself"),
            "{messages:?}"
        );
        assert!(prepare(&mut template(), "terraform-modules", root.path(), &one).is_empty());
    }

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
