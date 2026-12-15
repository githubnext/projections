//! terraform-modules' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_terraform_modules::collect;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "modules", "extractor": "terraform-modules", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(files);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

/// Configuration the fixtures don't have: an override file, a downloaded module, JSON configuration, a registry and a
/// Git module call, `for_each`, `dynamic` blocks, providers with aliases, a `moved` block, a `terraform` block, and
/// secret-sounding names that only identify or describe a secret.
const MAIN: &str = r#"terraform {
  required_version = ">= 1.6"
  backend "s3" {
    bucket = "state"
    key    = "app.tfstate"
  }
}

provider "aws" {
  region = "us-east-1"
}

provider "aws" {
  alias  = "west"
  region = "us-west-2"
}

module "vpc" {
  source  = "terraform-aws-modules/vpc/aws"
  version = "5.1.0"
  name    = "app"
}

module "labels" {
  source = "git::https://example.com/labels.git?ref=v1"
}

resource "aws_security_group" "app" {
  provider = aws.west
  vpc_id   = module.vpc.vpc_id
  name     = module.labels.id

  dynamic "ingress" {
    for_each = var.ports
    content {
      from_port = ingress.value
      to_port   = ingress.value
    }
  }
}

resource "aws_secretsmanager_secret" "db" {
  for_each   = toset(["primary", "replica"])
  name       = "db-${each.key}"
  kms_key_id = "alias/app"
  secret_string = "written-out"
}

variable "ports" {
  type    = list(number)
  default = [80, 443]
}

data "aws_caller_identity" "current" {}

output "account" {
  value = data.aws_caller_identity.current.account_id
}

moved {
  from = aws_security_group.web
  to   = aws_security_group.app
}
"#;

#[test]
fn terraform_modules_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let tree = scratch.path().join("fixtures");
    copy(&fixtures(), &tree);
    for revision in ["network/before", "network/after", "moves", "secrets", "invalid"] {
        check(&revision.replace('/', "-"), &tree.join(revision), json!({}));
    }
    let after = tree.join("network/after");
    check("network-after-without-examples", &after, json!({"exclude": ["examples/**"]}));
    check("network-after-flow-log", &after, json!({"include": ["modules/flow-log/*.tf"]}));
    check("network-after-nothing", &after, json!({"include": ["nothing/**"]}));
    check("network-after-null-inputs", &after, json!({"include": null, "exclude": null}));
    check("network-after-invalid-glob", &after, json!({"include": ["["]}));

    let app = scratch.path().join("app");
    write(&app, "main.tf", MAIN);
    write(
        &app,
        "override.tf",
        "resource \"aws_security_group\" \"app\" {\n  name = \"overridden\"\n}\n",
    );
    write(&app, "dev_override.tf", "variable \"ports\" {\n  default = [8080]\n}\n");
    write(&app, "extra.tf.json", "{\"variable\": {\"region\": {}}}\n");
    write(&app, ".terraform/modules/vpc/main.tf", "resource \"aws_vpc\" \"this\" {}\n");
    check("app", &app, json!({}));

    let empty = scratch.path().join("empty");
    write(&empty, "README.md", "No Terraform yet\n");
    check("empty", &empty, json!({}));
}
