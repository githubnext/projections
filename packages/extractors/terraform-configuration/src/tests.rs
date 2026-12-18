use crate::configuration::configures_root;
use crate::expressions::{references, text};
use crate::values::{sensitive_name, values};
use std::collections::BTreeMap;

fn paths(source: &str) -> Vec<String> {
    let expression = hcl::edit::parser::parse_expr(source).unwrap();
    references(&expression, &[]).into_iter().map(|path| path.join(".")).collect()
}

#[test]
fn references_are_attribute_paths_without_indexes_or_bound_names() {
    assert_eq!(paths(r#"aws_subnet.private[count.index].id"#), ["aws_subnet.private.id"]);
    assert_eq!(paths(r#"module.vpc[0].vpc_id"#), ["module.vpc.vpc_id"]);
    assert_eq!(paths(r#""${var.name}-${local.suffix}""#), ["var.name", "local.suffix"]);
    // Names a for expression or template binds are not references; what it iterates is.
    assert_eq!(
        paths(r#"{ for k, subnet in var.subnets : k => subnet.id if subnet.public }"#),
        ["var.subnets"]
    );
    assert_eq!(paths(r#""%{for s in aws_subnet.a}${s.id}%{endfor}""#), ["aws_subnet.a"]);
    // Built-in names and lone identifiers aren't declarations.
    assert!(paths(r#"[each.key, count.index, path.module, self.id, terraform.workspace, string]"#).is_empty());
    assert_eq!(
        paths(r#"lookup(var.tags, "Name", data.aws_region.current.name)"#),
        ["var.tags", "data.aws_region.current.name"]
    );
    assert_eq!(paths(r#"aws_instance.web[*].id"#), ["aws_instance.web.id"]);
}

#[test]
fn expressions_read_as_one_canonical_line() {
    let parse = |source: &str| text(&hcl::edit::parser::parse_expr(source).unwrap());
    assert_eq!(parse("[\n  \"a\",\n  \"b\",\n]"), parse(r#"["a","b"]"#));
    assert_eq!(parse("var.enabled  ?  1 : 0"), "var.enabled ? 1 : 0");
    assert!(!parse("{\n  a = 1\n  b = var.x\n}").contains('\n'));
}

#[test]
fn root_configurations_have_a_backend_cloud_or_provider_block() {
    assert!(configures_root("terraform {\n  backend \"s3\" {}\n}\n"));
    assert!(configures_root("terraform {\n  cloud {\n    organization = \"o\"\n  }\n}\n"));
    assert!(configures_root("provider \"aws\" {\n  region = \"us-east-1\"\n}\n"));
    // A reusable module only says which providers it needs.
    assert!(!configures_root(
        "terraform {\n  required_providers {\n    aws = { source = \"hashicorp/aws\" }\n  }\n}\nresource \"aws_vpc\" \"this\" {}\n"
    ));
    assert!(!configures_root("this is { not hcl"));
}

#[test]
fn only_secret_sounding_names_are_sensitive() {
    for name in [
        "password",
        "master_password",
        "client_secret",
        "auth_token",
        "private_key",
        "connection_string",
    ] {
        assert!(sensitive_name(name), "{name}");
    }
    for name in [
        "key",
        "kms_key_id",
        "secret_name",
        "key_name",
        "secret_arn",
        "manage_master_user_password_rotation",
        "name",
    ] {
        assert!(!sensitive_name(name), "{name}");
    }
}

fn block_values(source: &str) -> BTreeMap<String, String> {
    let body = hcl::edit::parser::parse_body(source).unwrap();
    let mut out = BTreeMap::new();
    values(&body, "", &mut out, &sensitive_name);
    out
}

fn pairs(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn a_url_written_as_an_argument_loses_its_credentials() {
    assert_eq!(
        block_values("source = \"git::https://user:canary-terraform@git.example.test/modules.git?ref=v1\"\n"),
        pairs(&[("source", "\"git::https://git.example.test/modules.git?ref=v1\"")])
    );
}

#[test]
fn a_url_s_password_goes_whole_wherever_the_url_is_written() {
    for (source, expected) in [
        (
            r#"url = "https://user:dummy pass@example.test/repo""#,
            r#""https://example.test/repo""#,
        ),
        (
            r#"urls = ["https://user:dummy pass@example.test", "team@example.test"]"#,
            r#"["https://example.test", "team@example.test"]"#,
        ),
        (
            r#"url = "https://${var.user}:dummy pass@example.test/x""#,
            r#""https://example.test/x""#,
        ),
        (
            r#"url = "https://${var.service_user}:dummy-password@example.test/path""#,
            r#""https://example.test/path""#,
        ),
        (r#"url = "https://${var.host}/path""#, r#""https://${var.host}/path""#),
        (
            r#"url = "https://${ var.user }:dummy pass@example.test/x""#,
            r#""https://example.test/x""#,
        ),
        (r#"url = "https:user:dummy pass@example.test/x""#, r#""https:example.test/x""#),
        (
            r#"url = "https://${replace(var.u, "} ", "")}:dummy pass@example.test/x""#,
            r#""https://example.test/x""#,
        ),
        (
            r#"url = "${lower("https://user:dummy pass@example.test/x")}""#,
            r#""${lower("https://example.test/x")}""#,
        ),
        (r#"url = "https://user:80\"b@example.test/x""#, r#""https://example.test/x""#),
        (r#"url = "ht\ttps://canary@example.test/x""#, r#""ht\ttps://example.test/x""#),
        (
            r#"url = "https://${f("a\\")}/x/${var.u}:dummy pass@example.test/y""#,
            r#""https://${f("a\\")}/x/${var.u}:dummy pass@example.test/y""#,
        ),
        (
            r#"url = "https://${f("a\\", "/")}:dummy pass@example.test/y""#,
            r#""https://example.test/y""#,
        ),
        (r#"url = "https://user:a\\b c@example.test/x\\y""#, r#""https://example.test/x\\y""#),
    ] {
        let values = block_values(&format!("{source}\n"));
        let written = values.values().next().unwrap();
        assert_eq!(written, expected, "{source}");
    }
}

#[test]
fn a_value_that_can_t_be_cleaned_safely_is_withheld() {
    for source in [
        // The format string's credentials are its arguments.
        r#"url = format("https://%s:%s@example.test/x", "alice", "dummy-password")"#,
        // Without its credentials, the template's directive is left unmatched.
        r#"url = "https://u:dummy pass%{ if var.a }@x%{ endif }.example.test/y""#,
    ] {
        let values = block_values(&format!("{source}\n"));
        assert_eq!(values.values().next().unwrap(), "(sensitive value)", "{source}");
    }
    // A URL nested in its query supplies credentials from an argument too.
    let values = block_values("url = format(\"https://files.example.test/a?mirror=https://%s@m.example.test\", \"canary\")\n");
    assert_eq!(values.values().next().unwrap(), "(sensitive value)");
    // A format string whose credentials hold no verb keeps its arguments.
    let values = block_values("url = format(\"https://u:dummy-password@example.test/%s\", var.path)\n");
    assert_eq!(values.values().next().unwrap(), "format(\"https://example.test/%s\", var.path)");
}

#[test]
fn an_argument_that_holds_a_url_is_cleaned_as_one_whatever_it_holds() {
    let values = block_values("source = \"git::https://user:dummy pass@example.test/a b.git\"\n");
    assert_eq!(values.values().next().unwrap(), "\"git::https://example.test/a b.git\"");
    // Under any other name, a password that starts with digits never passes for a port.
    let values = block_values("targets = \"https://user:123 canary@example.test/repo\"\n");
    assert_eq!(values.values().next().unwrap(), "\"https://example.test/repo\"");
}

#[test]
fn a_string_holding_a_private_use_character_is_cleaned_all_the_same() {
    let values = block_values("url = \"https://user:dummy pass@example.test/\u{E000}\u{E002}\"\n");
    let written = values.values().next().unwrap();
    assert!(!written.contains("dummy"), "{written}");
}

#[test]
fn a_heredoc_that_is_one_url_loses_its_whole_password() {
    let values = block_values("url = <<EOT\nhttps://user:dummy pass@example.test/repo\nEOT\n");
    let written = values.values().next().unwrap();
    assert!(!written.contains("dummy"), "{written}");
    assert!(written.contains("https://example.test/repo"), "{written}");
}

#[test]
fn text_that_only_starts_with_a_link_keeps_its_other_words() {
    for source in [
        r#"description = "https://docs.example.test contact ops@example.test""#,
        "description = <<EOT\nhttps://docs.example.test contact ops@example.test\nEOT",
    ] {
        let values = block_values(&format!("{source}\n"));
        let written = values.values().next().unwrap();
        assert!(written.contains("https://docs.example.test contact ops@example.test"), "{written}");
    }
}

#[test]
fn a_lone_nested_block_keeps_its_keys_when_a_second_is_added() {
    let one = block_values("ingress {\n  from_port = 443\n}\n");
    assert_eq!(one, pairs(&[("ingress[0].from_port", "443")]));
    let two = block_values("ingress {\n  from_port = 443\n}\ningress {\n  from_port = 80\n}\n");
    assert_eq!(two, pairs(&[("ingress[0].from_port", "443"), ("ingress[1].from_port", "80")]));
    // Every key the lone block had is still there, unchanged: only the new block's are added.
    assert!(one.iter().all(|(key, value)| two.get(key) == Some(value)));
    // Nested and labelled blocks are numbered the same way, lone or not.
    assert_eq!(
        block_values("dynamic \"route\" {\n  for_each = var.routes\n  content {\n    cidr_block = route.value\n  }\n}\n"),
        pairs(&[
            ("dynamic.route[0].for_each", "var.routes"),
            ("dynamic.route[0].content[0].cidr_block", "route.value"),
        ])
    );
}

#[test]
fn removing_or_reordering_unnamed_blocks_shifts_the_later_ones() {
    let three = block_values("ingress {\n  from_port = 22\n}\ningress {\n  from_port = 80\n}\ningress {\n  from_port = 443\n}\n");
    // Removing the middle block: the last one takes its number, so it reads as the middle one modified and the last removed.
    let without_middle = block_values("ingress {\n  from_port = 22\n}\ningress {\n  from_port = 443\n}\n");
    assert_eq!(
        without_middle,
        pairs(&[("ingress[0].from_port", "22"), ("ingress[1].from_port", "443")])
    );
    assert_eq!(three["ingress[0].from_port"], without_middle["ingress[0].from_port"]);
    assert!(!without_middle.contains_key("ingress[2].from_port"));
    // Reordering: each block takes its new position's number, so the same blocks read as modified.
    let reordered = block_values("ingress {\n  from_port = 443\n}\ningress {\n  from_port = 22\n}\ningress {\n  from_port = 80\n}\n");
    assert_eq!(
        reordered,
        pairs(&[
            ("ingress[0].from_port", "443"),
            ("ingress[1].from_port", "22"),
            ("ingress[2].from_port", "80"),
        ])
    );
}
