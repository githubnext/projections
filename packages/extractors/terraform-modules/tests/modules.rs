//! The module graph of a reusable module repository at two revisions, and its comparison.
//!
//! `network/before` and `network/after` are a module library (a root module,
//! `modules/flow-log` and `examples/complete`) before and after a change that
//! adds one NAT gateway per availability zone, renames the NAT gateway with a
//! `moved` block and adds log retention to the flow-log module. Their
//! extractions are goldens (`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them) and
//! the graph renderer's Terraform modules scenario.

use projections_extractor_sdk::testing::{self, Process, golden};
use projections_extractor_sdk::{Failed, Summaries};
use projections_extractor_terraform_modules::collect;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn listed(root: &Path, directory: &Path, files: &mut Vec<String>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            listed(root, &path, files);
        } else {
            files.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
}

fn try_extract(revision: &str, inputs: Value) -> anyhow::Result<Value> {
    let root = fixtures().join(revision);
    let mut files = vec![];
    listed(&root, &root, &mut files);
    files.sort();
    let definition = json!({"id":"modules","extractor":"terraform-modules","inputs":inputs});
    let extraction = testing::extract(&Process::new(&root).context(&root, definition).with_files(files), collect)?;
    projections_engine::normalize(&extraction, "").unwrap();
    Ok(extraction)
}

fn extract(revision: &str) -> Value {
    try_extract(revision, json!({})).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("no entity {id}"))
}

fn reference<'a>(extraction: &'a Value, from: &str, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "references" && r["from"] == from && r["to"] == to)
}

fn targets(extraction: &Value, from: &str) -> BTreeSet<String> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "references" && r["from"] == from)
        .map(|r| r["to"].as_str().unwrap().to_owned())
        .collect()
}

fn change<'a>(comparison: &'a Value, id: &str) -> &'a Value {
    comparison["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["collection"] == "entities"
                && (c["after"].as_array().unwrap().iter().any(|a| a == id) || c["before"].as_array().unwrap().iter().any(|b| b == id))
        })
        .unwrap_or_else(|| panic!("no change for {id}"))
}

#[test]
fn a_module_library_is_its_modules_declarations_and_their_references() {
    let base = extract("network/before");
    let head = extract("network/after");
    golden(&fixtures().join("network/before.expected.json"), &base);
    golden(&fixtures().join("network/after.expected.json"), &head);
    // The graph renderer's Terraform modules scenario is this extraction pair.
    let scenario = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/graph/fixtures");
    golden(&scenario.join("terraform-modules-before.json"), &base);
    golden(&scenario.join("terraform-modules-after.json"), &head);

    assert_eq!(head["vocabularies"], json!(["infrastructure/v0"]));
    assert_eq!(head["metadata"]["planned"], false);
    assert_eq!(head["metadata"]["modules"], 3);
    assert_eq!(head["metadata"]["unresolvedReferences"], 0);
    // Every directory with .tf files is a module boundary.
    for (id, label) in [
        ("module:.", "root module"),
        ("module:modules/flow-log", "modules/flow-log"),
        ("module:examples/complete", "examples/complete"),
    ] {
        assert_eq!(entity(&head, id)["kind"], "module");
        assert_eq!(entity(&head, id)["label"], label);
    }
    assert_eq!(
        entity(&head, "module:.")["data"]["values"]["required_providers.aws"],
        r#"{ source = "hashicorp/aws", version = ">= 5.40" }"#
    );

    // Resources keep their root addresses, as a plan names them; other modules' are prefixed.
    let nat = entity(&head, "aws_nat_gateway.this");
    assert_eq!(nat["kind"], "resource");
    assert_eq!(nat["label"], "this");
    assert_eq!(nat["data"]["type"], "aws_nat_gateway");
    assert_eq!(nat["data"]["provider"], "registry.terraform.io/hashicorp/aws");
    assert_eq!(nat["data"]["values"]["count"], "local.nat_gateway_count");
    assert_eq!(nat["evidence"][0]["source"], "main.tf");
    let policy = entity(&head, "modules/flow-log:data.aws_iam_policy_document.write");
    assert_eq!(policy["kind"], "data-source");
    assert_eq!(
        policy["data"]["values"]["statement[0].resources"],
        r#"["${aws_cloudwatch_log_group.this.arn}:*"]"#
    );
    assert_eq!(entity(&head, "var.azs")["kind"], "variable");
    assert_eq!(entity(&head, "var.azs")["data"]["values"]["type"], "list(string)");
    assert_eq!(entity(&head, "output.natgw_ids")["kind"], "output");
    assert_eq!(entity(&head, "local.nat_gateway_count")["kind"], "local");

    // References: variables, locals, resources (through dynamic blocks' iterators, not to them) and depends_on.
    assert_eq!(
        targets(&head, "local.nat_gateway_count"),
        ["var.azs", "var.enable_nat_gateway", "var.one_nat_gateway_per_az"]
            .map(String::from)
            .into()
    );
    assert_eq!(
        targets(&head, "aws_route_table.private"),
        [
            "aws_nat_gateway.this",
            "aws_vpc.this",
            "local.create_private",
            "local.nat_gateway_count",
            "local.tags"
        ]
        .map(String::from)
        .into()
    );
    assert_eq!(
        reference(&head, "aws_route_table.private", "aws_nat_gateway.this").unwrap()["data"]["attributes"],
        json!(["dynamic.route"])
    );
    let explicit = reference(&head, "aws_eip.nat", "aws_internet_gateway.this").unwrap();
    assert_eq!(explicit["data"]["dependsOn"], true);
    assert_eq!(explicit["confidence"], "derived");
    assert!(
        reference(
            &head,
            "modules/flow-log:aws_iam_role_policy.this",
            "modules/flow-log:data.aws_iam_policy_document.write"
        )
        .is_some()
    );

    // Module calls to local modules are followed: arguments to the called module's variables, outputs to its outputs.
    let call = entity(&head, "examples/complete:module.vpc");
    assert_eq!(call["kind"], "module");
    assert_eq!(call["data"]["source"], "../../");
    assert_eq!(call["data"]["localModule"], ".");
    assert_eq!(
        reference(&head, "examples/complete:module.vpc", "var.one_nat_gateway_per_az").unwrap()["data"]["attributes"],
        json!(["one_nat_gateway_per_az"])
    );
    assert!(reference(&head, "examples/complete:module.flow_log", "examples/complete:module.vpc").is_some());
    assert!(reference(&head, "examples/complete:module.vpc", "output.vpc_id").is_some());
    assert!(reference(&head, "examples/complete:module.flow_log", "modules/flow-log:var.retention_in_days").is_some());
    let remote = entity(&head, "examples/complete:module.endpoints");
    assert_eq!(remote["data"]["source"], "terraform-aws-modules/vpc/aws//modules/vpc-endpoints");
    assert_eq!(remote["data"]["version"], "~> 5.0");
    assert!(remote["data"].get("localModule").is_none());

    // The comparison: what the code declares, changed.
    let comparison = projections_comparator_default::compare(&base, &head, &json!({})).unwrap();
    assert_eq!(change(&comparison, "var.one_nat_gateway_per_az")["status"], "added");
    assert_eq!(change(&comparison, "output.natgw_ids")["status"], "added");
    assert_eq!(change(&comparison, "output.nat_public_ips")["status"], "removed");
    assert_eq!(change(&comparison, "aws_eip.nat")["status"], "modified");
    assert_eq!(
        change(&comparison, "modules/flow-log:aws_cloudwatch_log_group.this")["status"],
        "modified"
    );
    // A moved block renames the declaration, and its relationships move with it.
    let moved = change(&comparison, "aws_nat_gateway.this");
    assert_eq!(moved["before"], json!(["aws_nat_gateway.nat"]));
    assert_eq!(entity(&head, "aws_nat_gateway.this")["previousIds"], json!(["aws_nat_gateway.nat"]));
    let vpc = comparison["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["collection"] == "entities" && c["after"].as_array().unwrap().iter().any(|a| a == "aws_vpc.this"));
    assert!(vpc.is_none_or(|c| c["status"] == "unchanged"));
}

#[test]
fn secrets_written_out_are_replaced_and_references_are_kept() {
    let extraction = extract("secrets");
    let text = extraction.to_string();
    assert!(!text.contains("never-persist"), "{text}");
    assert!(!text.contains("fixture-token-in-an-object"), "{text}");
    let database = entity(&extraction, "aws_db_instance.this");
    assert_eq!(database["data"]["values"]["password"], "(sensitive value)");
    assert_eq!(database["data"]["values"]["username"], "var.admin_password");
    // A tag's key names it; it isn't a key.
    assert_eq!(database["data"]["values"]["tag[0].key"], r#""Name""#);
    let password = &entity(&extraction, "var.admin_password")["data"]["values"];
    assert_eq!(password["default"], "(sensitive value)");
    assert_eq!(password["type"], "string");
    assert_eq!(entity(&extraction, "var.api")["data"]["values"]["default"], "(sensitive value)");
    // A local is redacted as an argument of its name is, and keeps its references.
    assert_eq!(
        entity(&extraction, "local.db_password")["data"]["values"]["value"],
        "(sensitive value)"
    );
    assert_eq!(
        entity(&extraction, "local.db_username")["data"]["values"]["value"],
        "var.admin_password"
    );
    assert!(reference(&extraction, "local.db_username", "var.admin_password").is_some());
}

#[test]
fn move_chains_keep_every_former_address_and_whole_module_reads_follow_every_output() {
    let extraction = extract("moves");
    // `a` moved to `b`, then `b` to `c`: `c` was both, nearest first, and so were its relationships.
    assert_eq!(
        entity(&extraction, "aws_instance.c")["previousIds"],
        json!(["aws_instance.b", "aws_instance.a"])
    );
    let previous = reference(&extraction, "aws_eip.this", "aws_instance.c").unwrap()["previousIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(previous.len(), 2, "{previous:?}");
    assert!(
        previous[0].contains("aws_instance.b") && previous[1].contains("aws_instance.a"),
        "{previous:?}"
    );
    // `module.network`, read whole, is every output the called module declares; an inferred reference isn't `depends_on`.
    assert!(reference(&extraction, "output.network", "module.network").is_some());
    for output in ["modules/network:output.vpc_id", "modules/network:output.subnet_ids"] {
        let edge = reference(&extraction, "module.network", output).unwrap_or_else(|| panic!("no reference to {output}"));
        assert!(edge["data"].get("dependsOn").is_none(), "{edge}");
    }
    assert_eq!(extraction["metadata"]["unresolvedReferences"], 0);
}

#[test]
fn inputs_choose_the_modules_and_invalid_files_are_named() {
    let without_examples = try_extract("network/after", json!({"exclude":["examples/**"]})).unwrap();
    assert_eq!(without_examples["metadata"]["modules"], 2);
    assert!(
        without_examples["entities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| !e["id"].as_str().unwrap().starts_with("examples/"))
    );
    let flow_log = try_extract("network/after", json!({"include":["modules/flow-log/*.tf"]})).unwrap();
    assert_eq!(flow_log["metadata"]["modules"], 1);
    // A file that doesn't parse fails in the built-in's own words, located where the parser stopped.
    let failed = Failed::summarized(&try_extract("invalid", json!({})).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A .tf file doesn't parse as Terraform's configuration language: fix it, or leave it out with inputs.exclude"
    );
    let first = failed.first.unwrap();
    assert_eq!(first.location().as_deref(), Some("main.tf:2:16"));
}
