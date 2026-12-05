use crate::configuration::configures_root;
use crate::expressions::{references, text};
use crate::values::sensitive_name;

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
